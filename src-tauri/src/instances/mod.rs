
pub mod import;
pub mod misc;
pub mod mods;
pub mod servers;
pub mod worlds;

use crate::error::{AppError, Result};
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderInfo {
    #[serde(rename = "type")]
    pub kind: String,
    pub version: String,
}

impl LoaderInfo {
    pub fn vanilla() -> Self {
        Self {
            kind: "vanilla".into(),
            version: String::new(),
        }
    }

    pub fn is_vanilla(&self) -> bool {
        self.kind == "vanilla" || self.kind.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InstanceSettings {
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    pub jvm_args: String,
    pub game_args: String,
    pub java_path: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub pre_launch: String,
    pub post_launch: String,
    pub performance_preset: String,
    pub auto_backup_saves: bool,
    pub backup_keep: u32,
}

impl Default for InstanceSettings {
    fn default() -> Self {
        Self {
            memory_min_mb: 1024,
            memory_max_mb: 4096,
            jvm_args: String::new(),
            game_args: String::new(),
            java_path: String::new(),
            width: 854,
            height: 480,
            fullscreen: false,
            pre_launch: String::new(),
            post_launch: String::new(),
            performance_preset: "balanced".into(),
            auto_backup_saves: false,
            backup_keep: 10,
        }
    }
}

impl InstanceSettings {
    pub fn from_global(settings: &Settings) -> Self {
        Self {
            memory_min_mb: settings.memory_min_mb,
            memory_max_mb: settings.memory_max_mb,
            jvm_args: settings.jvm_args.clone(),
            game_args: settings.game_args.clone(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    pub game_version: String,
    #[serde(default = "LoaderInfo::vanilla")]
    pub loader: LoaderInfo,
    pub version_id: String,
    #[serde(default)]
    pub group: Option<String>,
    pub created_at: i64,
    #[serde(default)]
    pub last_played: Option<i64>,
    #[serde(default)]
    pub play_time_secs: u64,
    #[serde(default)]
    pub settings: InstanceSettings,
}

impl Instance {
    pub fn dir(&self, paths: &Paths) -> PathBuf {
        paths.instance_dir(&self.id)
    }

    pub fn game_dir(&self, paths: &Paths) -> PathBuf {
        paths.instance_dir(&self.id).join("minecraft")
    }

    pub fn icon_path(&self, paths: &Paths) -> Option<PathBuf> {
        self.icon
            .as_ref()
            .map(|icon| paths.instance_dir(&self.id).join(icon))
            .filter(|path| path.is_file())
    }
}

pub fn ensure_layout(paths: &Paths, id: &str) -> Result<PathBuf> {
    let root = paths.instance_dir(id);
    let game = root.join("minecraft");
    for dir in [
        game.clone(),
        game.join("mods"),
        game.join("resourcepacks"),
        game.join("shaderpacks"),
        game.join("saves"),
        game.join("datapacks"),
        game.join("screenshots"),
        game.join("config"),
        game.join("crash-reports"),
        root.join("logs"),
        root.join("natives"),
        root.join("backups"),
    ] {
        std::fs::create_dir_all(&dir)
            .map_err(|e| AppError::io(format!("Не удалось создать {}", dir.display()), e))?;
    }
    Ok(root)
}

pub fn instance_file(paths: &Paths, id: &str) -> PathBuf {
    paths.instance_dir(id).join("instance.json")
}

pub fn save_instance(paths: &Paths, instance: &Instance) -> Result<()> {
    let file = instance_file(paths, &instance.id);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(instance)?;
    let temp = file.with_extension("json.tmp");
    std::fs::write(&temp, json)?;
    std::fs::rename(&temp, &file)
        .map_err(|e| AppError::io("Не удалось сохранить настройки сборки", e))?;
    Ok(())
}

pub fn load_instance(paths: &Paths, id: &str) -> Result<Instance> {
    let file = instance_file(paths, id);
    if !file.is_file() {
        return Err(AppError::not_found(format!("Сборка {id} не найдена")));
    }
    let raw = std::fs::read_to_string(&file)?;
    let instance: Instance = serde_json::from_str(&raw)
        .map_err(|e| AppError::new("instance", format!("Повреждён instance.json: {e}")))?;
    Ok(instance)
}

pub fn list_instances(paths: &Paths) -> Result<Vec<Instance>> {
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(paths.instances()) else {
        return Ok(result);
    };
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().to_string();
        if let Ok(instance) = load_instance(paths, &id) {
            result.push(instance);
        }
    }
    result.sort_by(|a, b| {
        b.last_played
            .unwrap_or(0)
            .cmp(&a.last_played.unwrap_or(0))
            .then(b.created_at.cmp(&a.created_at))
    });
    Ok(result)
}

pub fn delete_instance(paths: &Paths, id: &str) -> Result<()> {
    let dir = paths.instance_dir(id);
    if !dir.exists() {
        return Err(AppError::not_found("Сборка не найдена"));
    }
    if dir == paths.root {
        return Err(AppError::new("path", "Некорректный путь сборки"));
    }
    std::fs::remove_dir_all(&dir)
        .map_err(|e| AppError::io("Не удалось удалить папку сборки", e))?;
    Ok(())
}

pub fn copy_instance(paths: &Paths, source_id: &str, new_name: &str) -> Result<Instance> {
    let source = load_instance(paths, source_id)?;
    let id = uuid::Uuid::new_v4().to_string();
    let target = paths.instance_dir(&id);
    copy_dir_recursive(&source.dir(paths), &target)?;

    let mut instance = source;
    instance.id = id;
    instance.name = new_name.trim().to_string();
    instance.created_at = chrono::Utc::now().timestamp();
    instance.last_played = None;
    instance.play_time_secs = 0;
    save_instance(paths, &instance)?;
    Ok(instance)
}

pub fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_dir() {
            total = total.saturating_add(dir_size(&entry.path()));
        } else {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

pub fn copy_dir_recursive(source: &Path, target: &Path) -> Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            if path
                .file_name()
                .map(|name| name == "natives" || name == "logs")
                .unwrap_or(false)
            {
                continue;
            }
            copy_dir_recursive(&path, &destination)?;
        } else {
            std::fs::copy(&path, &destination)
                .map_err(|e| AppError::io(format!("Не удалось скопировать {}", path.display()), e))?;
        }
    }
    Ok(())
}

pub fn record_playtime(instance_dir: &Path, started_at: i64, seconds: u64) -> Result<()> {
    let file = instance_dir.join("instance.json");
    if !file.is_file() {
        return Ok(());
    }
    let raw = std::fs::read_to_string(&file)?;
    let mut instance: Instance = serde_json::from_str(&raw)?;
    instance.last_played = Some(started_at);
    instance.play_time_secs = instance.play_time_secs.saturating_add(seconds);
    let temp = file.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_string_pretty(&instance)?)?;
    std::fs::rename(&temp, &file)?;
    Ok(())
}


fn groups_file(paths: &Paths) -> PathBuf {
    paths.root.join("groups.json")
}

pub fn list_groups(paths: &Paths) -> Vec<String> {
    let Ok(raw) = std::fs::read_to_string(groups_file(paths)) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<String>>(&raw).unwrap_or_default()
}

pub fn save_groups(paths: &Paths, groups: &[String]) -> Result<()> {
    let file = groups_file(paths);
    std::fs::write(&file, serde_json::to_string_pretty(groups)?)?;
    Ok(())
}

pub fn add_group(paths: &Paths, name: &str) -> Result<Vec<String>> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::new("group", "Название группы не может быть пустым"));
    }
    let mut groups = list_groups(paths);
    if !groups.iter().any(|group| group == name) {
        groups.push(name.to_string());
        save_groups(paths, &groups)?;
    }
    Ok(groups)
}

pub fn remove_group(paths: &Paths, name: &str) -> Result<Vec<String>> {
    let mut groups = list_groups(paths);
    groups.retain(|group| group != name);
    save_groups(paths, &groups)?;
    for mut instance in list_instances(paths)? {
        if instance.group.as_deref() == Some(name) {
            instance.group = None;
            save_instance(paths, &instance)?;
        }
    }
    Ok(groups)
}

pub fn rename_group(paths: &Paths, old: &str, new: &str) -> Result<Vec<String>> {
    let new = new.trim();
    if new.is_empty() {
        return Err(AppError::new("group", "Название группы не может быть пустым"));
    }
    let mut groups = list_groups(paths);
    for group in groups.iter_mut() {
        if group == old {
            *group = new.to_string();
        }
    }
    groups.sort();
    groups.dedup();
    save_groups(paths, &groups)?;
    for mut instance in list_instances(paths)? {
        if instance.group.as_deref() == Some(old) {
            instance.group = Some(new.to_string());
            save_instance(paths, &instance)?;
        }
    }
    Ok(groups)
}


pub fn mods_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    instance.game_dir(paths).join("mods")
}
pub fn resourcepacks_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    instance.game_dir(paths).join("resourcepacks")
}
pub fn shaderpacks_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    instance.game_dir(paths).join("shaderpacks")
}
pub fn datapacks_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    instance.game_dir(paths).join("datapacks")
}
pub fn saves_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    instance.game_dir(paths).join("saves")
}
pub fn screenshots_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    instance.game_dir(paths).join("screenshots")
}
pub fn logs_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    paths.instance_dir(&instance.id).join("logs")
}
pub fn backups_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    paths.instance_dir(&instance.id).join("backups")
}

pub fn content_dir(instance: &Instance, paths: &Paths, kind: &str) -> PathBuf {
    match kind {
        "resourcepack" => resourcepacks_dir(instance, paths),
        "shader" => shaderpacks_dir(instance, paths),
        "datapack" => datapacks_dir(instance, paths),
        _ => mods_dir(instance, paths),
    }
}
