
use crate::error::{AppError, Result};
use crate::minecraft::arguments::{build_game_arguments, build_jvm_arguments, feature_map};
use crate::minecraft::install::client_jar_path;
use crate::minecraft::libraries::classpath;
use crate::minecraft::manifest::ResolvedVersion;
use crate::minecraft::natives::extract_natives;
use crate::state::paths::Paths;
use crate::state::AppState;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Debug, Clone)]
pub struct LaunchAuth {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub xuid: Option<String>,
    pub client_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SkinAgent {
    pub jar: PathBuf,
    pub api: String,
}

#[derive(Debug, Clone)]
pub struct LaunchRequest {
    pub instance_id: String,
    pub instance_name: String,
    pub instance_dir: PathBuf,
    pub game_dir: PathBuf,
    pub version_id: String,
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    pub jvm_preset: String,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub java_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub quick_join: Option<(String, u16)>,
    pub auth: LaunchAuth,
    pub logging_file: Option<PathBuf>,
    pub skin_agent: Option<SkinAgent>,
    pub restore_dirs: Vec<(PathBuf, PathBuf)>,
}

const SAFE_MODE_DIRS: [&str; 3] = ["mods", "resourcepacks", "shaderpacks"];
const SAFE_MODE_SUFFIX: &str = ".lunex-off";

/// Restores folders left disabled by a previous safe-mode launch that ended
/// before the launcher could put them back.
pub fn recover_safe_mode(game_dir: &Path) {
    for name in SAFE_MODE_DIRS {
        let original = game_dir.join(name);
        let disabled = game_dir.join(format!("{name}{SAFE_MODE_SUFFIX}"));
        if disabled.is_dir() {
            restore_pair(&original, &disabled);
        }
    }
}

pub fn enable_safe_mode(game_dir: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut pairs = Vec::new();
    for name in SAFE_MODE_DIRS {
        let original = game_dir.join(name);
        let disabled = game_dir.join(format!("{name}{SAFE_MODE_SUFFIX}"));
        if !original.is_dir() {
            continue;
        }
        if disabled.exists() {
            restore_pair(&original, &disabled);
        }
        if std::fs::rename(&original, &disabled).is_ok() {
            pairs.push((original, disabled));
        }
    }
    pairs
}

pub fn restore_safe_mode(pairs: &[(PathBuf, PathBuf)]) {
    for (original, disabled) in pairs {
        restore_pair(original, disabled);
    }
}

fn restore_pair(original: &Path, disabled: &Path) {
    if !disabled.exists() {
        return;
    }
    if !original.exists() {
        if let Err(error) = std::fs::rename(disabled, original) {
            tracing::warn!(
                "Не удалось вернуть {}: {error}",
                original.display()
            );
        }
        return;
    }
    // Both folders exist: move back only files that are missing.
    if let Ok(entries) = std::fs::read_dir(disabled) {
        for entry in entries.flatten() {
            let target = original.join(entry.file_name());
            if !target.exists() {
                let _ = std::fs::rename(entry.path(), target);
            }
        }
    }
    let _ = std::fs::remove_dir_all(disabled);
}

#[derive(Default)]
pub struct GameManager {
    pub child: Mutex<Option<tokio::process::Child>>,
    pub instance_id: Mutex<Option<String>>,
    pub pid: AtomicU32,
    pub stop_requested: AtomicBool,
}

impl GameManager {
    pub fn is_running(&self) -> bool {
        self.pid.load(Ordering::SeqCst) != 0
    }

    pub fn current_instance(&self) -> Option<String> {
        self.instance_id.lock().ok().and_then(|id| id.clone())
    }

    pub fn stop(&self) -> Result<()> {
        self.stop_requested.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                child
                    .start_kill()
                    .map_err(|e| AppError::io("Не удалось остановить игру", e))?;
                return Ok(());
            }
        }
        Err(AppError::new("not_running", "Игра не запущена"))
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameLogPayload {
    instance_id: String,
    line: String,
    level: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameStartedPayload {
    instance_id: String,
    pid: u32,
    started_at: i64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameStoppedPayload {
    instance_id: String,
    exit_code: Option<i32>,
    killed: bool,
    play_time_seconds: u64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameCrashPayload {
    instance_id: String,
    exit_code: Option<i32>,
    hints: Vec<crate::logs::CrashHint>,
    crash_report: Option<String>,
    log_path: Option<String>,
}

pub async fn launch_game(
    app: AppHandle,
    state: &AppState,
    paths: &Paths,
    resolved: &ResolvedVersion,
    request: LaunchRequest,
) -> Result<u32> {
    if state.game.is_running() {
        return Err(AppError::new(
            "already_running",
            "Игра уже запущена. Сначала остановите текущий процесс.",
        ));
    }

    let client_jar = client_jar_path(paths, resolved)?;
    let mut class_path = vec![client_jar];
    class_path.extend(classpath(resolved, paths)?);

    let natives_dir = request.instance_dir.join("natives").join(&request.version_id);
    std::fs::create_dir_all(&natives_dir)?;
    extract_natives(resolved, paths, &natives_dir)?;

    let classpath_string = std::env::join_paths(&class_path)
        .map_err(|e| AppError::msg(format!("Некорректный classpath: {e}")))?
        .to_string_lossy()
        .to_string();
    let separator = if cfg!(windows) { ";" } else { ":" };

    let custom_resolution = request.width > 0 && request.height > 0;
    let features = feature_map(custom_resolution);
    let mut vars: HashMap<String, String> = HashMap::new();
    vars.insert("auth_player_name".into(), request.auth.username.clone());
    vars.insert("version_name".into(), request.version_id.clone());
    vars.insert(
        "game_directory".into(),
        request.game_dir.to_string_lossy().to_string(),
    );
    vars.insert(
        "assets_root".into(),
        paths.assets().to_string_lossy().to_string(),
    );
    vars.insert("assets_index_name".into(), resolved.assets.clone());
    vars.insert(
        "auth_uuid".into(),
        request.auth.uuid.replace('-', ""),
    );
    vars.insert("auth_access_token".into(), request.auth.access_token.clone());
    vars.insert("auth_session".into(), request.auth.access_token.clone());
    vars.insert("user_type".into(), request.auth.user_type.clone());
    vars.insert(
        "clientid".into(),
        request.auth.client_id.clone().unwrap_or_default(),
    );
    vars.insert("auth_xuid".into(), request.auth.xuid.clone().unwrap_or_default());
    vars.insert("version_type".into(), "Lunex".into());
    vars.insert("user_properties".into(), "{}".into());
    vars.insert(
        "natives_directory".into(),
        natives_dir.to_string_lossy().to_string(),
    );
    vars.insert("classpath".into(), classpath_string);
    vars.insert("classpath_separator".into(), separator.into());
    vars.insert(
        "library_directory".into(),
        paths.libraries().to_string_lossy().to_string(),
    );
    vars.insert(
        "game_assets".into(),
        paths.assets().join("virtual/legacy").to_string_lossy().to_string(),
    );
    vars.insert("launcher_name".into(), "Lunex".into());
    vars.insert(
        "launcher_version".into(),
        env!("CARGO_PKG_VERSION").into(),
    );
    vars.insert("resolution_width".into(), request.width.to_string());
    vars.insert("resolution_height".into(), request.height.to_string());
    vars.insert(
        "quickPlayPath".into(),
        paths.logs().join("quickPlay").to_string_lossy().to_string(),
    );
    if let Some(logging) = &request.logging_file {
        vars.insert("path".into(), logging.to_string_lossy().to_string());
    }

    let mut jvm_args = build_jvm_arguments(
        resolved,
        &vars,
        &features,
        request.memory_min_mb,
        request.memory_max_mb,
        &request.jvm_args,
    );
    let preset_args =
        crate::minecraft::optimize::preset_args(&request.jvm_preset, request.memory_max_mb);
    if !preset_args.is_empty() {
        let insert_at = jvm_args
            .iter()
            .position(|arg| arg.starts_with("-Xmx"))
            .map(|index| index + 1)
            .unwrap_or(0);
        for (offset, arg) in preset_args.into_iter().enumerate() {
            jvm_args.insert(insert_at + offset, arg);
        }
    }

    if let Some(agent) = &request.skin_agent {
        jvm_args.push(format!("-javaagent:{}={}", agent.jar.display(), agent.api));
        jvm_args.push("-Dauthlibinjector.noShowServerName".into());
    }

    if cfg!(target_os = "macos") {
        if let Some(position) = jvm_args.iter().position(|arg| arg == "-XstartOnFirstThread") {
            let arg = jvm_args.remove(position);
            jvm_args.insert(0, arg);
        }
    }

    let mut game_args = build_game_arguments(resolved, &vars, &features);
    if resolved.arguments.game.is_empty() {
        if custom_resolution {
            game_args.push("--width".into());
            game_args.push(request.width.to_string());
            game_args.push("--height".into());
            game_args.push(request.height.to_string());
        }
    }
    if request.fullscreen && !game_args.iter().any(|arg| arg == "--fullscreen") {
        game_args.push("--fullscreen".into());
    }
    if let Some((host, port)) = &request.quick_join {
        game_args.push("--server".into());
        game_args.push(host.clone());
        game_args.push("--port".into());
        game_args.push(port.to_string());
    }
    game_args.extend(request.game_args.iter().cloned());

    let log_dir = request.instance_dir.join("logs");
    std::fs::create_dir_all(&log_dir)?;
    let timestamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let latest_log = log_dir.join("latest.log");
    let session_log = log_dir.join(format!("game-{timestamp}.log"));
    let _ = std::fs::write(&latest_log, "");
    let mut log_file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&session_log)
        .await?;
    let _ = log_file
        .write_all(
            format!(
                "Lunex Launcher — {} ({})\nJava: {}\nVersion: {}\nGame dir: {}\n\n",
                request.instance_name,
                timestamp,
                request.java_path.display(),
                request.version_id,
                request.game_dir.display()
            )
            .as_bytes(),
        )
        .await;
    let log_file = Arc::new(tokio::sync::Mutex::new(log_file));

    let mut command = tokio::process::Command::new(&request.java_path);
    command
        .args(&jvm_args)
        .arg(&resolved.main_class)
        .args(&game_args)
        .current_dir(&request.game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::process::hide_console(&mut command);

    tracing::info!(
        "Запуск {} (Java {}, {} МБ)",
        resolved.id,
        request.java_path.display(),
        request.memory_max_mb
    );

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            restore_safe_mode(&request.restore_dirs);
            return Err(AppError::new(
                "spawn",
                format!(
                    "Не удалось запустить Java ({}): {error}. Проверьте путь к Java в настройках сборки.",
                    request.java_path.display()
                ),
            ));
        }
    };

    let pid = child.id().unwrap_or(0);
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    {
        let mut guard = state
            .game
            .child
            .lock()
            .map_err(|_| AppError::msg("Блокировка процесса игры повреждена"))?;
        *guard = Some(child);
    }
    if let Ok(mut id) = state.game.instance_id.lock() {
        *id = Some(request.instance_id.clone());
    }
    state.game.pid.store(pid, Ordering::SeqCst);
    state.game.stop_requested.store(false, Ordering::SeqCst);

    let started_at = chrono::Utc::now().timestamp();
    let _ = app.emit(
        "game:started",
        GameStartedPayload {
            instance_id: request.instance_id.clone(),
            pid,
            started_at,
        },
    );

    let buffer: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));

    if let Some(stdout) = stdout {
        spawn_reader(
            app.clone(),
            request.instance_id.clone(),
            stdout,
            "stdout",
            log_file.clone(),
            latest_log.clone(),
            buffer.clone(),
        );
    }
    if let Some(stderr) = stderr {
        spawn_reader(
            app.clone(),
            request.instance_id.clone(),
            stderr,
            "stderr",
            log_file.clone(),
            latest_log.clone(),
            buffer.clone(),
        );
    }

    spawn_waiter(
        app,
        request.instance_id,
        request.instance_dir,
        started_at,
        buffer,
        latest_log,
        session_log,
        request.restore_dirs,
    );

    Ok(pid)
}

fn spawn_reader<R>(
    app: AppHandle,
    instance_id: String,
    stream: R,
    stream_name: &'static str,
    log_file: Arc<tokio::sync::Mutex<tokio::fs::File>>,
    latest_log: PathBuf,
    buffer: Arc<Mutex<VecDeque<String>>>,
) where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut reader = BufReader::new(stream).lines();
        loop {
            match reader.next_line().await {
                Ok(Some(line)) => {
                    let level = crate::logs::line_level(&line);
                    let _ = app.emit(
                        "game:log",
                        GameLogPayload {
                            instance_id: instance_id.clone(),
                            line: line.clone(),
                            level: level.into(),
                        },
                    );
                    {
                        let mut file = log_file.lock().await;
                        let _ = file.write_all(format!("{line}\n").as_bytes()).await;
                        let _ = file.flush().await;
                    }
                    let _ = append_line(&latest_log, &line);
                    if let Ok(mut buffer) = buffer.lock() {
                        if buffer.len() >= 2000 {
                            buffer.pop_front();
                        }
                        buffer.push_back(line);
                    }
                }
                Ok(None) => break,
                Err(_) => break,
            }
        }
        if stream_name == "stderr" {
            let _ = app.emit(
                "game:log",
                GameLogPayload {
                    instance_id,
                    line: "[Lunex] Поток stderr завершён".into(),
                    level: "debug".into(),
                },
            );
        }
    });
}

fn append_line(path: &PathBuf, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{line}")
}

#[allow(clippy::too_many_arguments)]
fn spawn_waiter(
    app: AppHandle,
    instance_id: String,
    instance_dir: PathBuf,
    started_at: i64,
    buffer: Arc<Mutex<VecDeque<String>>>,
    latest_log: PathBuf,
    session_log: PathBuf,
    restore_dirs: Vec<(PathBuf, PathBuf)>,
) {
    tokio::spawn(async move {
        let start = std::time::Instant::now();
        let mut exit_code: Option<i32> = None;
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            let state = app.state::<AppState>();
            let mut finished = false;
            if let Ok(mut guard) = state.game.child.lock() {
                match guard.as_mut() {
                    Some(child) => match child.try_wait() {
                        Ok(Some(status)) => {
                            exit_code = status.code();
                            guard.take();
                            finished = true;
                        }
                        Ok(None) => {}
                        Err(error) => {
                            tracing::warn!("Ошибка ожидания процесса игры: {error}");
                            guard.take();
                            finished = true;
                        }
                    },
                    None => finished = true,
                }
            } else {
                finished = true;
            }
            if finished {
                break;
            }
        }

        let state = app.state::<AppState>();
        restore_safe_mode(&restore_dirs);
        state.game.pid.store(0, Ordering::SeqCst);
        if let Ok(mut id) = state.game.instance_id.lock() {
            *id = None;
        }
        let killed = state.game.stop_requested.swap(false, Ordering::SeqCst);
        let play_time = start.elapsed().as_secs();

        let _ = crate::instances::record_playtime(&instance_dir, started_at, play_time);

        let _ = app.emit(
            "game:stopped",
            GameStoppedPayload {
                instance_id: instance_id.clone(),
                exit_code,
                killed,
                play_time_seconds: play_time,
            },
        );

        if !killed && exit_code != Some(0) {
            let lines: Vec<String> = buffer
                .lock()
                .map(|b| b.iter().cloned().collect())
                .unwrap_or_default();
            let hints = crate::logs::analyze(&lines);
            let game_dir = instance_dir.join("minecraft");
            let crash_report = crate::logs::latest_crash_report(&game_dir)
                .map(|path| path.to_string_lossy().to_string());
            let _ = app.emit(
                "game:crash",
                GameCrashPayload {
                    instance_id,
                    exit_code,
                    hints,
                    crash_report,
                    log_path: Some(session_log.to_string_lossy().to_string()),
                },
            );
            let _ = latest_log;
        }
    });
}
