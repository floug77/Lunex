use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use once_cell::sync::{Lazy, OnceCell};
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::error::{AppError, Result};

const POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSessionInfo {
    pub id: String,
    pub app: String,
    pub playing: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSnapshot {
    pub active: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app: String,
    pub session_id: String,
    pub sessions: Vec<MediaSessionInfo>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub app_volume: bool,
    pub has_thumbnail: bool,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_toggle: bool,
    pub can_seek: bool,
    pub art_version: u64,
    pub art: Option<String>,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            active: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            app: String::new(),
            session_id: String::new(),
            sessions: Vec::new(),
            playing: false,
            position_ms: 0,
            duration_ms: 0,
            volume: 1.0,
            muted: false,
            app_volume: false,
            has_thumbnail: false,
            can_next: false,
            can_prev: false,
            can_toggle: false,
            can_seek: false,
            art_version: 0,
            art: None,
        }
    }
}

enum MediaCommand {
    Toggle,
    Next,
    Previous,
    SetVolume(f32),
    SetMuted(bool),
    Seek(i64),
    SelectSession(Option<String>),

    Refresh,

    Resubscribe,
}

static STATE: Lazy<RwLock<MediaSnapshot>> = Lazy::new(|| RwLock::new(MediaSnapshot::default()));
static COMMANDS: Lazy<Mutex<Option<Sender<MediaCommand>>>> = Lazy::new(|| Mutex::new(None));
static ENABLED: AtomicBool = AtomicBool::new(true);
static STARTED: OnceCell<()> = OnceCell::new();

pub fn start(app: AppHandle) {
    if STARTED.set(()).is_err() {
        return;
    }

    let (sender, receiver) = channel();
    *COMMANDS.lock() = Some(sender.clone());

    if let Err(error) = std::thread::Builder::new()
        .name("lunex-media".into())
        .spawn(move || worker(app, receiver, sender))
    {
        tracing::warn!("Не удалось запустить поток медиацентра: {error}");
    }
}

pub fn set_enabled(enabled: bool) {
    let previous = ENABLED.swap(enabled, Ordering::Relaxed);
    if previous == enabled {
        return;
    }
    if !enabled {
        *STATE.write() = MediaSnapshot::default();
    }
    let _ = send(MediaCommand::Refresh);
}

pub fn status() -> MediaSnapshot {
    STATE.read().clone()
}

pub fn control(action: &str) -> Result<()> {
    let command = match action {
        "toggle" => MediaCommand::Toggle,
        "next" => MediaCommand::Next,
        "previous" | "prev" => MediaCommand::Previous,
        other => {
            return Err(AppError::new(
                "media_action",
                format!("Неизвестное действие плеера: {other}"),
            ))
        }
    };
    send(command)
}

pub fn set_volume(volume: f32) -> Result<()> {
    send(MediaCommand::SetVolume(volume.clamp(0.0, 1.0)))
}

pub fn set_muted(muted: bool) -> Result<()> {
    send(MediaCommand::SetMuted(muted))
}

pub fn seek(position_ms: i64) -> Result<()> {
    send(MediaCommand::Seek(position_ms.max(0)))
}

pub fn select_session(session_id: Option<String>) -> Result<()> {
    send(MediaCommand::SelectSession(session_id))
}

pub fn refresh() -> Result<()> {
    send(MediaCommand::Refresh)
}

fn send(command: MediaCommand) -> Result<()> {
    let guard = COMMANDS.lock();
    match guard.as_ref() {
        Some(sender) => sender
            .send(command)
            .map_err(|_| AppError::msg("Медиацентр недоступен")),
        None => Ok(()),
    }
}

fn worker(app: AppHandle, receiver: Receiver<MediaCommand>, sender: Sender<MediaCommand>) {
    let mut runtime = platform::Runtime::new(sender);
    let mut last_state = String::new();

    loop {
        match receiver.recv_timeout(POLL_INTERVAL) {
            Ok(command) => {
                runtime.dispatch(command);
                while let Ok(next) = receiver.try_recv() {
                    runtime.dispatch(next);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        if !ENABLED.load(Ordering::Relaxed) {
            if last_state != "disabled" {
                last_state = "disabled".to_string();
                *STATE.write() = MediaSnapshot::default();
                let _ = app.emit("media:changed", MediaSnapshot::default());
            }
            continue;
        }
        if last_state == "disabled" {
            last_state.clear();
        }

        let (snapshot, art_changed) = runtime.poll();

        let mut comparable = snapshot.clone();
        comparable.art = None;
        let serialized = serde_json::to_string(&comparable).unwrap_or_default();
        if serialized == last_state && !art_changed {
            continue;
        }
        last_state = serialized;

        let mut stored = snapshot.clone();
        if snapshot.active {
            if !art_changed {
                stored.art = STATE.read().art.clone();
            }
        } else {
            stored.art = None;
        }
        *STATE.write() = stored;

        let mut payload = snapshot;
        if !art_changed {
            payload.art = None;
        }
        let _ = app.emit("media:changed", payload);
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use windows::core::{Interface, BOOL, HSTRING, PWSTR};
    use windows::Foundation::TypedEventHandler;
    use windows::Media::Control::{
        CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
        PlaybackInfoChangedEventArgs,
    };
    use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, ISimpleAudioVolume,
        IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    const MAX_ART_BYTES: u64 = 8 * 1024 * 1024;

    struct AppVolume {
        app_id: String,
        volume: ISimpleAudioVolume,
    }

    pub struct Runtime {
        manager: Option<GlobalSystemMediaTransportControlsSessionManager>,

        manager_listening: bool,

        session: Option<(GlobalSystemMediaTransportControlsSession, i64, i64)>,
        volume: Option<IAudioEndpointVolume>,
        app_volume: Option<AppVolume>,
        selected: Option<String>,
        art_version: u64,
        art_done: bool,
        art_tries: u8,
        has_art: bool,
        last_track: String,

        sender: Sender<MediaCommand>,
    }

    impl Runtime {
        pub fn new(sender: Sender<MediaCommand>) -> Self {

            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            Self {
                manager: None,
                manager_listening: false,
                session: None,
                volume: None,
                app_volume: None,
                selected: None,
                art_version: 0,
                art_done: false,
                art_tries: 0,
                has_art: false,
                last_track: String::new(),
                sender,
            }
        }

        fn manager(&mut self) -> Option<&GlobalSystemMediaTransportControlsSessionManager> {
            if self.manager.is_none() {
                match GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
                    Ok(operation) => match operation.join() {
                        Ok(manager) => self.manager = Some(manager),
                        Err(error) => {
                            tracing::debug!("SMTC: не удалось создать менеджер: {error}")
                        }
                    },
                    Err(error) => tracing::debug!("SMTC: RequestAsync: {error}"),
                }
            }

            if !self.manager_listening {
                if let Some(manager) = self.manager.as_ref() {
                    let sender = self.sender.clone();
                    let handler = TypedEventHandler::<
                        GlobalSystemMediaTransportControlsSessionManager,
                        CurrentSessionChangedEventArgs,
                    >::new(move |_, _| {
                        let _ = sender.send(MediaCommand::Resubscribe);
                        Ok(())
                    });
                    match manager.CurrentSessionChanged(&handler) {
                        Ok(_) => self.manager_listening = true,
                        Err(error) => {
                            tracing::debug!("SMTC: CurrentSessionChanged: {error}")
                        }
                    }
                }
            }
            self.manager.as_ref()
        }

        fn pick_session(&mut self) -> Option<GlobalSystemMediaTransportControlsSession> {
            let selected = self.selected.clone();
            let manager = self.manager()?;
            if let Some(selected) = selected.as_deref() {
                if let Ok(sessions) = manager.GetSessions() {
                    let count = sessions.Size().unwrap_or(0);
                    for index in 0..count {
                        if let Ok(session) = sessions.GetAt(index) {
                            let id = hstring(session.SourceAppUserModelId().ok());
                            if id == selected {
                                return Some(session);
                            }
                        }
                    }
                }
            }
            manager.GetCurrentSession().ok()
        }

        fn resubscribe(&mut self) {

            if let Some((session, props_token, info_token)) = self.session.take() {
                let _ = session.RemoveMediaPropertiesChanged(props_token);
                let _ = session.RemovePlaybackInfoChanged(info_token);
            }

            let Some(session) = self.pick_session() else {
                return;
            };

            let props_sender = self.sender.clone();
            let props_handler = TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                MediaPropertiesChangedEventArgs,
            >::new(move |_, _| {
                let _ = props_sender.send(MediaCommand::Refresh);
                Ok(())
            });
            let props_token = session.MediaPropertiesChanged(&props_handler).ok();

            let info_sender = self.sender.clone();
            let info_handler = TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                PlaybackInfoChangedEventArgs,
            >::new(move |_, _| {
                let _ = info_sender.send(MediaCommand::Refresh);
                Ok(())
            });
            let info_token = session.PlaybackInfoChanged(&info_handler).ok();

            if props_token.is_some() || info_token.is_some() {
                self.session = Some((
                    session,
                    props_token.unwrap_or(0),
                    info_token.unwrap_or(0),
                ));
            }
        }

        fn volume(&mut self) -> Option<&IAudioEndpointVolume> {
            if self.volume.is_none() {
                let device: windows::core::Result<IAudioEndpointVolume> = unsafe {
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                        .and_then(|enumerator: IMMDeviceEnumerator| {
                            enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)
                        })
                        .and_then(|device| device.Activate(CLSCTX_ALL, None))
                };
                match device {
                    Ok(volume) => self.volume = Some(volume),
                    Err(error) => tracing::debug!("Аудиоустройство недоступно: {error}"),
                }
            }
            self.volume.as_ref()
        }

        fn app_volume_for(&mut self, app_id: &str) -> Option<&ISimpleAudioVolume> {
            if self
                .app_volume
                .as_ref()
                .map(|cached| cached.app_id == app_id)
                .unwrap_or(false)
            {
                return self.app_volume.as_ref().map(|cached| &cached.volume);
            }
            self.app_volume = None;
            let manager: windows::core::Result<IAudioSessionManager2> = unsafe {
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .and_then(|enumerator: IMMDeviceEnumerator| {
                        enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)
                    })
                    .and_then(|device| {
                        device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                    })
            };
            let Ok(manager) = manager else {
                return None;
            };
            let Ok(sessions) = (unsafe { manager.GetSessionEnumerator() }) else {
                return None;
            };
            let Ok(count) = (unsafe { sessions.GetCount() }) else {
                return None;
            };
            for index in 0..count {
                let Ok(control) = (unsafe { sessions.GetSession(index) }) else {
                    continue;
                };
                let Ok(control) = control.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(pid) = (unsafe { control.GetProcessId() }) else {
                    continue;
                };
                let Some(exe) = process_name(pid) else {
                    continue;
                };
                if !matches_app(app_id, &exe) {
                    continue;
                }
                let Ok(volume) = control.cast::<ISimpleAudioVolume>() else {
                    continue;
                };
                self.app_volume = Some(AppVolume {
                    app_id: app_id.to_string(),
                    volume,
                });
                return self.app_volume.as_ref().map(|cached| &cached.volume);
            }
            None
        }

        fn active_app_id(&mut self) -> Option<String> {
            self.pick_session().map(|session| {
                hstring(session.SourceAppUserModelId().ok())
            })
        }

        pub fn dispatch(&mut self, command: MediaCommand) {
            match command {
                MediaCommand::Resubscribe => self.resubscribe(),
                MediaCommand::SelectSession(session_id) => {
                    self.selected = session_id.filter(|value| !value.trim().is_empty());
                    self.app_volume = None;
                    self.session = None;
                    self.resubscribe();
                }
                other => self.apply(other),
            }
        }

        pub fn apply(&mut self, command: MediaCommand) {
            match command {

                MediaCommand::Toggle => self.with_session(|session| {
                    let _ = session.TryTogglePlayPauseAsync();
                }),
                MediaCommand::Next => self.with_session(|session| {
                    let _ = session.TrySkipNextAsync();
                }),
                MediaCommand::Previous => self.with_session(|session| {
                    let _ = session.TrySkipPreviousAsync();
                }),
                MediaCommand::SetVolume(level) => {
                    let app_id = self.active_app_id();
                    let mut applied = false;
                    if let Some(app_id) = app_id.as_deref() {
                        if let Some(volume) = self.app_volume_for(app_id) {
                            applied = unsafe {
                                volume
                                    .SetMasterVolume(level, std::ptr::null())
                                    .is_ok()
                            };
                        }
                    }
                    if !applied {
                        if let Some(volume) = self.volume() {
                            let _ = unsafe {
                                volume.SetMasterVolumeLevelScalar(level, std::ptr::null())
                            };
                        }
                    }
                }
                MediaCommand::SetMuted(muted) => {
                    let app_id = self.active_app_id();
                    let mut applied = false;
                    if let Some(app_id) = app_id.as_deref() {
                        if let Some(volume) = self.app_volume_for(app_id) {
                            applied =
                                unsafe { volume.SetMute(muted, std::ptr::null()).is_ok() };
                        }
                    }
                    if !applied {
                        if let Some(volume) = self.volume() {
                            let _ = unsafe { volume.SetMute(muted, std::ptr::null()) };
                        }
                    }
                }
                MediaCommand::Seek(position_ms) => self.with_session(|session| {
                    let _ = session.TryChangePlaybackPositionAsync(position_ms * 10_000);
                }),
                MediaCommand::Refresh | MediaCommand::Resubscribe | MediaCommand::SelectSession(_) => {}
            }
        }

        fn with_session<F>(&mut self, action: F)
        where
            F: FnOnce(&GlobalSystemMediaTransportControlsSession),
        {
            if let Some(session) = self.pick_session() {
                action(&session);
            }
        }

        pub fn poll(&mut self) -> (MediaSnapshot, bool) {
            let mut snapshot = MediaSnapshot::default();
            let mut art_changed = false;

            if self.session.is_none() {
                self.resubscribe();
            }

            let mut entries: Vec<(GlobalSystemMediaTransportControlsSession, String)> = Vec::new();
            if let Some(manager) = self.manager() {
                if let Ok(sessions) = manager.GetSessions() {
                    let count = sessions.Size().unwrap_or(0);
                    for index in 0..count {
                        if let Ok(session) = sessions.GetAt(index) {
                            let id = hstring(session.SourceAppUserModelId().ok());
                            entries.push((session, id));
                        }
                    }
                }
            }

            if let Some(selected) = self.selected.clone() {
                if !entries.iter().any(|(_, id)| id == &selected) {
                    self.selected = None;
                }
            }

            let chosen = self
                .selected
                .as_ref()
                .and_then(|selected| {
                    entries
                        .iter()
                        .find(|(_, id)| id == selected)
                        .cloned()
                })
                .or_else(|| {
                    self.manager()
                        .and_then(|manager| manager.GetCurrentSession().ok())
                        .map(|session| {
                            let id = hstring(session.SourceAppUserModelId().ok());
                            (session, id)
                        })
                });

            let active_id = chosen.as_ref().map(|(_, id)| id.clone());
            for (session, id) in &entries {
                let playing = session
                    .GetPlaybackInfo()
                    .ok()
                    .and_then(|info| info.PlaybackStatus().ok())
                    .map(|status| {
                        status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                    })
                    .unwrap_or(false);
                snapshot.sessions.push(MediaSessionInfo {
                    id: id.clone(),
                    app: friendly_app(id),
                    playing,
                    active: active_id.as_deref() == Some(id.as_str()),
                });
            }

            let mut app_volume_applied = false;
            if let Some(app_id) = active_id.as_deref() {
                if let Some(volume) = self.app_volume_for(app_id) {
                    if let Ok(level) = unsafe { volume.GetMasterVolume() } {
                        snapshot.volume = level;
                        app_volume_applied = true;
                    }
                    if let Ok(muted) = unsafe { volume.GetMute() } {
                        snapshot.muted = muted.as_bool();
                    }
                }
            }
            snapshot.app_volume = app_volume_applied;
            if !app_volume_applied {
                if let Some(volume) = self.volume() {
                    if let Ok(level) = unsafe { volume.GetMasterVolumeLevelScalar() } {
                        snapshot.volume = level;
                    }
                    if let Ok(muted) = unsafe { volume.GetMute() } {
                        snapshot.muted = muted.as_bool();
                    }
                }
            }

            if let Some((session, app_id)) = chosen {
                snapshot.active = true;
                snapshot.session_id = app_id.clone();
                snapshot.app = friendly_app(&app_id);

                let mut smtc_title = String::new();
                let mut smtc_artist = String::new();

                if let Ok(properties) = session
                    .TryGetMediaPropertiesAsync()
                    .and_then(|operation| operation.join())
                {
                    smtc_title = hstring(properties.Title().ok());
                    smtc_artist = hstring(properties.Artist().ok());
                    snapshot.title = smtc_title.clone();
                    snapshot.artist = smtc_artist.clone();
                    snapshot.album = hstring(properties.AlbumTitle().ok());

                    if app_id.to_ascii_lowercase().contains("spotify") {
                        if let Some((artist, title)) =
                            read_spotify_window_title().and_then(|t| parse_spotify_title(&t))
                        {
                            if artist != snapshot.artist || title != snapshot.title {
                                snapshot.title = title;
                                snapshot.artist = artist;
                                snapshot.album = String::new();
                            }
                        }
                    }
                }

                if let Ok(playback) = session.GetPlaybackInfo() {
                    if let Ok(status) = playback.PlaybackStatus() {
                        snapshot.playing = status
                            == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                    }
                    if let Ok(controls) = playback.Controls() {
                        snapshot.can_next = controls.IsNextEnabled().unwrap_or(false);
                        snapshot.can_prev = controls.IsPreviousEnabled().unwrap_or(false);
                        snapshot.can_toggle =
                            controls.IsPlayPauseToggleEnabled().unwrap_or(false);
                        snapshot.can_seek =
                            controls.IsPlaybackPositionEnabled().unwrap_or(false);
                    }
                }

                if let Ok(timeline) = session.GetTimelineProperties() {
                    snapshot.position_ms = timeline
                        .Position()
                        .map(|value| value.Duration.max(0) as u64 / 10_000)
                        .unwrap_or(0);
                    snapshot.duration_ms = timeline
                        .EndTime()
                        .map(|value| value.Duration.max(0) as u64 / 10_000)
                        .unwrap_or(0);
                }

                let track = format!(
                    "{}\u{1}{}\u{1}{}",
                    app_id, snapshot.title, snapshot.artist
                );
                if track != self.last_track {
                    self.last_track = track;
                    self.art_version = self.art_version.wrapping_add(1);
                    self.art_done = false;
                    self.art_tries = 0;
                    self.has_art = false;
                    art_changed = true;
                }

                if !self.art_done
                    && snapshot.title == smtc_title
                    && snapshot.artist == smtc_artist
                {
                    match read_thumbnail(&session) {
                        Some(art) => {
                            self.art_done = true;
                            self.has_art = true;
                            snapshot.art = Some(art);
                            art_changed = true;
                        }
                        None => {
                            self.art_tries = self.art_tries.saturating_add(1);
                            if self.art_tries >= 8 {
                                self.art_done = true;
                                self.has_art = false;
                            }
                        }
                    }
                }
            }

            snapshot.has_thumbnail = self.has_art && snapshot.active;
            snapshot.art_version = self.art_version;
            (snapshot, art_changed)
        }
    }

    fn friendly_app(raw: &str) -> String {
        let lower = raw.to_ascii_lowercase();
        if lower.contains("spotify") {
            return "Spotify".into();
        }
        if lower.contains("yandex") {
            return "Яндекс Музыка".into();
        }
        if lower.contains("musicbee") {
            return "MusicBee".into();
        }
        if lower.contains("vlc") {
            return "VLC".into();
        }
        let tail = raw
            .rsplit(|c| c == '!' || c == '\\' || c == '/')
            .next()
            .unwrap_or(raw)
            .trim();
        if tail.is_empty() {
            raw.trim().to_string()
        } else {
            tail.to_string()
        }
    }

    fn read_spotify_window_title() -> Option<String> {
        struct Found {
            title: Option<String>,
        }

        extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let found = unsafe { &mut *(lparam.0 as *mut Found) };
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() {
                    return BOOL(1);
                }
                let mut class_buf = [0u16; 64];
                let class_len = GetClassNameW(hwnd, &mut class_buf).max(0) as usize;
                let class = String::from_utf16_lossy(&class_buf[..class_len]);

                if !class.eq_ignore_ascii_case("Chrome_WidgetWin_1") {
                    return BOOL(1);
                }
                let mut title_buf = [0u16; 512];
                let title_len = GetWindowTextW(hwnd, &mut title_buf).max(0) as usize;
                let title = String::from_utf16_lossy(&title_buf[..title_len]);
                let title = title.trim();
                if title.is_empty() {
                    return BOOL(1);
                }

                let lower = title.to_lowercase();
                if lower == "spotify free" || lower == "spotify premium" {
                    return BOOL(1);
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == 0 || !is_spotify_process(pid) {
                    return BOOL(1);
                }
                found.title = Some(title.to_string());
                BOOL(0)
            }
        }

        let mut found = Found { title: None };
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut found as *mut Found as isize));
        }
        found.title
    }

    fn is_spotify_process(pid: u32) -> bool {
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            ok && String::from_utf16_lossy(&buf[..len as usize])
                .to_lowercase()
                .ends_with("spotify.exe")
        }
    }

    fn process_name(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            if !ok || len == 0 {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            path.rsplit(['\\', '/'])
                .next()
                .map(|name| name.to_string())
                .filter(|name| !name.is_empty())
        }
    }

    fn normalized(value: &str) -> String {
        value
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase()
    }

    fn matches_app(app_id: &str, exe: &str) -> bool {
        let app = normalized(app_id);
        let process = normalized(exe);
        if app.is_empty() || process.is_empty() {
            return false;
        }
        if app.contains(&process) || process.contains(&app) {
            return true;
        }
        let stem = process.trim_end_matches("exe");
        stem.len() >= 3 && app.contains(stem)
    }

    fn parse_spotify_title(title: &str) -> Option<(String, String)> {
        let (artist, track) = title.split_once(" - ")?;
        let artist = artist.trim();
        let track = track.trim();
        if artist.is_empty() || track.is_empty() {
            return None;
        }
        Some((artist.to_string(), track.to_string()))
    }

    fn hstring(value: Option<HSTRING>) -> String {
        value
            .map(|value| value.to_string_lossy())
            .unwrap_or_default()
    }

    fn read_thumbnail(session: &GlobalSystemMediaTransportControlsSession) -> Option<String> {
        let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let reference: IRandomAccessStreamReference = properties.Thumbnail().ok()?;
        let stream = reference.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > MAX_ART_BYTES {
            return None;
        }

        let input = stream.GetInputStreamAt(0).ok()?;
        let reader = DataReader::CreateDataReader(&input).ok()?;
        reader.LoadAsync(size as u32).ok()?.join().ok()?;

        let mut buffer = vec![0u8; size as usize];
        reader.ReadBytes(&mut buffer).ok()?;

        let mime = stream
            .ContentType()
            .map(|value| value.to_string_lossy())
            .unwrap_or_else(|_| "image/jpeg".into());

        use base64::Engine;
        let encoded = base64::engine::general_purpose::STANDARD.encode(&buffer);
        Some(format!("data:{mime};base64,{encoded}"))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub struct Runtime;

    impl Runtime {
        pub fn new(_sender: Sender<MediaCommand>) -> Self {
            Self
        }

        pub fn dispatch(&mut self, _command: MediaCommand) {}

        pub fn apply(&mut self, _command: MediaCommand) {}

        pub fn poll(&mut self) -> (MediaSnapshot, bool) {
            (MediaSnapshot::default(), false)
        }
    }
}
