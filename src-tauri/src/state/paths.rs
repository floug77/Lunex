
use crate::error::{AppError, Result};
use directories::BaseDirs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
}

fn portable_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let marker = dir.join("portable.txt");
    if marker.is_file() || dir.join("portable").is_dir() {
        Some(dir.join("LunexData"))
    } else {
        None
    }
}

impl Paths {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn is_portable() -> bool {
        portable_root().is_some()
    }

    pub fn config_dir() -> Result<PathBuf> {
        if let Some(root) = portable_root() {
            return Ok(root.join("config"));
        }
        let base = BaseDirs::new()
            .ok_or_else(|| AppError::msg("Не удалось определить системные папки пользователя"))?;
        Ok(base.config_dir().join("Lunex"))
    }

    pub fn default_data_dir() -> Result<PathBuf> {
        if let Some(root) = portable_root() {
            return Ok(root);
        }
        let base = BaseDirs::new()
            .ok_or_else(|| AppError::msg("Не удалось определить системные папки пользователя"))?;
        Ok(base.data_local_dir().join("Lunex"))
    }

    pub fn ensure(&self) -> Result<()> {
        for dir in [
            self.root.clone(),
            self.versions(),
            self.libraries(),
            self.assets(),
            self.assets_indexes(),
            self.assets_objects(),
            self.instances(),
            self.runtime(),
            self.icons(),
            self.logs(),
            self.temp(),
        ] {
            std::fs::create_dir_all(&dir)
                .map_err(|e| AppError::io(format!("Не удалось создать {}", dir.display()), e))?;
        }
        Ok(())
    }

    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }
    pub fn assets_indexes(&self) -> PathBuf {
        self.assets().join("indexes")
    }
    pub fn assets_objects(&self) -> PathBuf {
        self.assets().join("objects")
    }
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }
    pub fn runtime(&self) -> PathBuf {
        self.root.join("runtime")
    }
    pub fn icons(&self) -> PathBuf {
        self.root.join("icons")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn temp(&self) -> PathBuf {
        self.root.join("temp")
    }
    pub fn downloads_cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn db_file(&self) -> PathBuf {
        self.root.join("lunex.db")
    }
    pub fn instance_dir(&self, id: &str) -> PathBuf {
        self.instances().join(id)
    }

    pub fn settings_file() -> Result<PathBuf> {
        let dir = Self::config_dir()?;
        std::fs::create_dir_all(&dir)
            .map_err(|e| AppError::io("Не удалось создать папку настроек", e))?;
        Ok(dir.join("settings.json"))
    }

    pub fn safe_join(&self, base: &Path, relative: &str) -> Result<PathBuf> {
        let candidate = base.join(relative);
        let normalized = normalize(&candidate);
        let base_norm = normalize(base);
        if !normalized.starts_with(&base_norm) {
            return Err(AppError::new(
                "path_escape",
                "Путь выходит за пределы папки сборки",
            ));
        }
        Ok(normalized)
    }
}

pub fn normalize(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        use std::path::Component;
        match component {
            Component::ParentDir => {
                result.pop();
            }
            Component::CurDir => {}
            other => result.push(other.as_os_str()),
        }
    }
    result
}

pub fn java_binary_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

pub fn find_java_in_dir(dir: &Path) -> Option<PathBuf> {
    let name = java_binary_name();
    let direct = dir.join("bin").join(name);
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_java_in_dir(&path) {
                return Some(found);
            }
        }
    }
    None
}

pub fn open_folder(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path)
        .map_err(|e| AppError::io(format!("Не удалось создать {}", path.display()), e))?;
    let path_str = path.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&path_str)
            .spawn()
            .map_err(|e| AppError::io("Не удалось открыть проводник", e))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&path_str)
            .spawn()
            .map_err(|e| AppError::io("Не удалось открыть Finder", e))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&path_str)
            .spawn()
            .map_err(|e| AppError::io("Не удалось открыть файловый менеджер", e))?;
    }
    Ok(())
}
