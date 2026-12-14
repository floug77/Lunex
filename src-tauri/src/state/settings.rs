
use crate::error::{AppError, Result};
use crate::state::paths::Paths;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub accent: String,
    pub custom_accent: String,
    pub ui_scale: String,
    pub start_page: String,
    pub reduce_motion: bool,
    pub data_dir: Option<String>,
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    pub jvm_args: String,
    pub game_args: String,
    pub download_threads: u32,
    pub speed_limit_kbps: u32,
    pub proxy: String,
    pub discord_rpc: bool,
    pub music_integration: bool,
    pub music_widget_position: String,
    pub close_on_launch: bool,
    pub minimize_on_launch: bool,
    pub open_on_game_exit: bool,
    pub curseforge_api_key: String,
    pub microsoft_client_id: String,
    pub modrinth_user_agent: String,
    pub auto_install_dependencies: bool,
    pub auto_update_launcher: bool,
    pub update_channel: String,
    pub last_instance: Option<String>,
    pub show_snapshots: bool,
    pub show_old_versions: bool,
    pub onboarded: bool,
    pub active_account: Option<String>,
    pub lunex_skins: bool,
    pub skin_service_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        let total_mb = total_memory_mb();
        let recommended = (((total_mb / 2) / 512 * 512).clamp(2048, 8192)) as u32;
        Self {
            language: "ru".into(),
            theme: "light".into(),
            accent: "green".into(),
            custom_accent: String::new(),
            ui_scale: "normal".into(),
            start_page: "home".into(),
            reduce_motion: false,
            data_dir: None,
            memory_min_mb: 1024,
            memory_max_mb: recommended,
            jvm_args: String::new(),
            game_args: String::new(),
            download_threads: 12,
            speed_limit_kbps: 0,
            proxy: String::new(),
            discord_rpc: true,
            music_integration: true,
            music_widget_position: "sidebar".into(),
            close_on_launch: false,
            minimize_on_launch: true,
            open_on_game_exit: false,
            curseforge_api_key: String::new(),
            microsoft_client_id: String::new(),
            modrinth_user_agent: format!(
                "LunexLauncher/{} (lunex)",
                env!("CARGO_PKG_VERSION")
            ),
            auto_install_dependencies: true,
            auto_update_launcher: true,
            update_channel: "stable".into(),
            last_instance: None,
            show_snapshots: false,
            show_old_versions: false,
            onboarded: false,
            active_account: None,
            lunex_skins: true,
            skin_service_url: String::new(),
        }
    }
}

fn total_memory_mb() -> u64 {
    use sysinfo::System;
    let mut sys = System::new();
    sys.refresh_memory();
    let bytes = sys.total_memory();
    if bytes == 0 {
        8192
    } else {
        bytes / 1024 / 1024
    }
}

impl Settings {
    pub fn load() -> Result<Self> {
        let file = Paths::settings_file()?;
        let pending = crate::backup::take_pending_settings(&file);
        let source = pending.as_deref().unwrap_or(&file);
        if !source.exists() {
            let settings = Self::default();
            settings.save()?;
            return Ok(settings);
        }
        let raw = std::fs::read_to_string(source)
            .map_err(|e| AppError::io("Не удалось прочитать настройки", e))?;
        let result = match serde_json::from_str::<Settings>(&raw) {
            Ok(mut settings) => {
                settings.sanitize();
                Self::migrate_skin_sharing(&file, &mut settings);
                Ok(settings)
            }
            Err(error) => {
                tracing::warn!("settings.json повреждён, используются значения по умолчанию: {error}");
                let settings = Self::default();
                settings.save()?;
                Ok(settings)
            }
        };
        if pending.is_some() {
            let _ = std::fs::remove_file(&file);
            if let Ok(settings) = &result {
                let _ = settings.save();
            }
            if let Some(path) = pending {
                let _ = std::fs::remove_file(path);
            }
            tracing::info!("Настройки восстановлены из резервной копии");
        }
        result
    }

    /// Enables skin sharing exactly once for installations updated from 1.5.5,
    /// where the option was forced off and had no toggle.
    fn migrate_skin_sharing(file: &std::path::Path, settings: &mut Settings) {
        let Some(root) = file.parent() else {
            return;
        };
        let marker = root.join("skins-sharing-enabled");
        if marker.exists() {
            return;
        }
        if !settings.lunex_skins {
            settings.lunex_skins = true;
            let _ = settings.save();
        }
        let _ = std::fs::write(&marker, b"1");
    }

    pub fn save(&self) -> Result<()> {
        let file = Paths::settings_file()?;
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(&file, json)
            .map_err(|e| AppError::io("Не удалось сохранить настройки", e))?;
        Ok(())
    }

    pub fn sanitize(&mut self) {
        if self.download_threads == 0 {
            self.download_threads = 8;
        }
        self.download_threads = self.download_threads.clamp(1, 64);
        if self.memory_max_mb < 512 {
            self.memory_max_mb = 2048;
        }
        if self.memory_min_mb > self.memory_max_mb {
            self.memory_min_mb = self.memory_max_mb;
        }
        if !["light", "dark", "system"].contains(&self.theme.as_str()) {
            self.theme = "light".into();
        }
        if self.accent == "amber" {
            self.accent = "yellow".into();
        } else if self.accent == "slate" {
            self.accent = "gray".into();
        }
        if !["green", "blue", "sky", "yellow", "orange", "red", "gray", "custom"]
            .contains(&self.accent.as_str())
        {
            self.accent = "green".into();
        }
        let hex = self.custom_accent.trim().to_lowercase();
        let hex_valid = hex.len() == 7
            && hex.starts_with('#')
            && hex[1..].chars().all(|c| c.is_ascii_hexdigit());
        self.custom_accent = if hex_valid { hex } else { String::new() };
        if !["small", "normal", "large"].contains(&self.ui_scale.as_str()) {
            self.ui_scale = "normal".into();
        }
        if !["home", "instances", "browse"].contains(&self.start_page.as_str()) {
            self.start_page = "home".into();
        }
        if !["sidebar", "corner", "off"].contains(&self.music_widget_position.as_str()) {
            self.music_widget_position = "sidebar".into();
        }
        if !["stable", "beta"].contains(&self.update_channel.as_str()) {
            self.update_channel = "stable".into();
        }
        let service = self
            .skin_service_url
            .trim()
            .trim_end_matches('/')
            .to_string();
        self.skin_service_url = if service.is_empty()
            || service.starts_with("https://")
            || service.starts_with("http://localhost")
            || service.starts_with("http://127.0.0.1")
        {
            service
        } else {
            String::new()
        };
    }

    pub fn resolve_data_dir(&self) -> Result<PathBuf> {
        if let Some(custom) = &self.data_dir {
            if !custom.trim().is_empty() {
                return Ok(PathBuf::from(custom));
            }
        }
        Paths::default_data_dir()
    }

    pub fn build_http_client(&self) -> Result<reqwest::Client> {
        let mut builder = reqwest::Client::builder()
            .user_agent(&self.modrinth_user_agent)
            .connect_timeout(std::time::Duration::from_secs(20))
            .timeout(std::time::Duration::from_secs(120))
            .redirect(reqwest::redirect::Policy::limited(10));
        if !self.proxy.trim().is_empty() {
            let proxy = reqwest::Proxy::all(self.proxy.trim())
                .map_err(|e| AppError::msg(format!("Некорректный адрес прокси: {e}")))?;
            builder = builder.proxy(proxy);
        }
        builder
            .build()
            .map_err(|e| AppError::http("Не удалось создать HTTP-клиент", e))
    }
}
