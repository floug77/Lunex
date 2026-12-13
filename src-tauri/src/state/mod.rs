
pub mod db;
pub mod paths;
pub mod settings;

use crate::download::DownloadManager;
use crate::error::Result;
use crate::minecraft::launch::GameManager;
use parking_lot::{Mutex, RwLock};
use paths::Paths;
use rusqlite::Connection;
use settings::Settings;

pub struct AppState {
    pub http: RwLock<reqwest::Client>,
    pub db: Mutex<Connection>,
    pub settings: RwLock<Settings>,
    pub paths: RwLock<Paths>,
    pub downloads: DownloadManager,
    pub game: GameManager,
}

impl AppState {
    pub fn initialize() -> Result<Self> {
        let mut settings = Settings::load()?;
        let root = settings.resolve_data_dir()?;
        let paths = Paths::new(root);
        paths.ensure()?;
        crate::backup::apply_pending_restore(&paths);
        let connection = db::open(&paths.db_file())?;
        let removed = db::purge_legacy_offline(&connection)?;
        if !removed.is_empty() {
            for account in &removed {
                crate::lunex_account::delete_session(&paths, &account.id);
                crate::skins_service::forget_published(&paths, &account.username);
                let skin = paths
                    .root
                    .join("skins")
                    .join(format!("{}.png", account.id.replace(':', "_")));
                let _ = std::fs::remove_file(skin);
            }
            if settings
                .active_account
                .as_ref()
                .map(|id| removed.iter().any(|account| &account.id == id))
                .unwrap_or(false)
            {
                settings.active_account = None;
                settings.save()?;
            }
        }
        let http = settings.build_http_client()?;
        tracing::info!("Папка данных: {}", paths.root.display());
        Ok(Self {
            http: RwLock::new(http),
            db: Mutex::new(connection),
            settings: RwLock::new(settings),
            paths: RwLock::new(paths),
            downloads: DownloadManager::new(),
            game: GameManager::default(),
        })
    }

    pub fn paths(&self) -> Paths {
        self.paths.read().clone()
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().clone()
    }

    pub fn client(&self) -> reqwest::Client {
        self.http.read().clone()
    }

    pub fn apply_settings(&self, mut settings: Settings) -> Result<()> {
        settings.sanitize();
        settings.save()?;
        if let Ok(client) = settings.build_http_client() {
            *self.http.write() = client;
        }
        *self.settings.write() = settings;
        Ok(())
    }

    pub fn relocate(&self, new_root: std::path::PathBuf) -> Result<()> {
        let new_paths = Paths::new(new_root);
        new_paths.ensure()?;
        let connection = db::open(&new_paths.db_file())?;
        let removed = db::purge_legacy_offline(&connection)?;
        for account in &removed {
            crate::lunex_account::delete_session(&new_paths, &account.id);
            crate::skins_service::forget_published(&new_paths, &account.username);
            let skin = new_paths
                .root
                .join("skins")
                .join(format!("{}.png", account.id.replace(':', "_")));
            let _ = std::fs::remove_file(skin);
        }
        *self.db.lock() = connection;
        *self.paths.write() = new_paths;
        Ok(())
    }
}
