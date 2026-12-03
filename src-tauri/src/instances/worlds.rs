
use crate::error::{AppError, Result};
use crate::instances::{backups_dir, saves_dir, Instance};
use crate::minecraft::nbt;
use crate::state::paths::Paths;
use serde::Serialize;
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldEntry {
    pub folder: String,
    pub name: String,
    pub size: u64,
    pub last_played: Option<i64>,
    pub last_modified: i64,
    pub game_mode: Option<String>,
    pub hardcore: bool,
    pub icon: Option<String>,
}

pub fn list_worlds(instance: &Instance, paths: &Paths) -> Result<Vec<WorldEntry>> {
    let dir = saves_dir(instance, paths);
    std::fs::create_dir_all(&dir)?;
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(result);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let folder = entry.file_name().to_string_lossy().to_string();
        if folder.starts_with('.') {
            continue;
        }
        let level_dat = path.join("level.dat");
        let name = nbt::world_name(&level_dat).unwrap_or_else(|| folder.clone());
        let last_played = nbt::world_last_played(&level_dat);
        let last_modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);
        let (game_mode, hardcore) = read_world_info(&level_dat);
        let icon_path = path.join("icon.png");
        let icon = if icon_path.is_file() {
            Some(icon_path.to_string_lossy().to_string())
        } else {
            None
        };
        result.push(WorldEntry {
            folder,
            name,
            size: dir_size(&path),
            last_played,
            last_modified,
            game_mode,
            hardcore,
            icon,
        });
    }
    result.sort_by(|a, b| b.last_modified.cmp(&a.last_modified));
    Ok(result)
}

fn read_world_info(level_dat: &Path) -> (Option<String>, bool) {
    let Ok(root) = nbt::read_nbt_file(level_dat) else {
        return (None, false);
    };
    let Some(data) = root.get("Data") else {
        return (None, false);
    };
    let hardcore = data
        .get("hardcore")
        .and_then(|value| value.as_i64())
        .map(|value| value != 0)
        .unwrap_or(false);
    let mode = data
        .get("GameType")
        .and_then(|value| value.as_i64())
        .map(|value| match value {
            1 => "creative",
            2 => "adventure",
            3 => "spectator",
            _ => "survival",
        })
        .map(|value| value.to_string());
    (mode, hardcore)
}

pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(metadata) = entry.metadata() {
                if metadata.is_dir() {
                    stack.push(path);
                } else {
                    total += metadata.len();
                }
            }
        }
    }
    total
}

pub fn backup_world(instance: &Instance, paths: &Paths, folder: &str) -> Result<String> {
    let source = saves_dir(instance, paths).join(folder);
    if !source.is_dir() {
        return Err(AppError::not_found("Мир не найден"));
    }
    let backups = backups_dir(instance, paths);
    std::fs::create_dir_all(&backups)?;
    let safe_name: String = folder
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let file_name = format!("{safe_name}-{timestamp}.zip");
    let target = backups.join(&file_name);
    let file = std::fs::File::create(&target)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    add_dir_to_zip(&mut zip, &source, folder, options)?;
    zip.finish()?;
    Ok(target.to_string_lossy().to_string())
}

fn add_dir_to_zip(
    zip: &mut zip::ZipWriter<std::fs::File>,
    source: &Path,
    prefix: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let zip_name = format!("{prefix}/{name}");
        if path.is_dir() {
            zip.add_directory(format!("{zip_name}/"), options)?;
            add_dir_to_zip(zip, &path, &zip_name, options)?;
        } else {
            zip.start_file(zip_name, options)?;
            let mut file = std::fs::File::open(&path)?;
            std::io::copy(&mut file, zip)?;
        }
    }
    Ok(())
}

pub fn backup_all_worlds(instance: &Instance, paths: &Paths) -> Result<Option<String>> {
    let saves = saves_dir(instance, paths);
    if !saves.is_dir() {
        return Ok(None);
    }
    let has_worlds = std::fs::read_dir(&saves)?
        .flatten()
        .any(|entry| entry.path().is_dir());
    if !has_worlds {
        return Ok(None);
    }
    let backups = backups_dir(instance, paths);
    std::fs::create_dir_all(&backups)?;
    let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let target = backups.join(format!("auto-saves-{timestamp}.zip"));
    let file = std::fs::File::create(&target)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    add_dir_to_zip(&mut zip, &saves, "saves", options)?;
    zip.finish()?;
    Ok(Some(target.to_string_lossy().to_string()))
}

pub fn prune_auto_backups(instance: &Instance, paths: &Paths, keep: usize) -> Result<u64> {
    let dir = backups_dir(instance, paths);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(0);
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().map(|ext| ext == "zip").unwrap_or(false)
                && path
                    .file_name()
                    .map(|name| name.to_string_lossy().starts_with("auto-"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
    });
    let mut removed = 0;
    while files.len() > keep.max(1) {
        let path = files.remove(0);
        if std::fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn delete_world(instance: &Instance, paths: &Paths, folder: &str) -> Result<()> {
    let saves = saves_dir(instance, paths);
    let target = paths.safe_join(&saves, folder)?;
    if !target.is_dir() {
        return Err(AppError::not_found("Мир не найден"));
    }
    std::fs::remove_dir_all(&target)
        .map_err(|e| AppError::io("Не удалось удалить мир", e))?;
    Ok(())
}

pub fn prune_backups(instance: &Instance, paths: &Paths, keep: usize) -> Result<u64> {
    let dir = backups_dir(instance, paths);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(0);
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().map(|e| e == "zip").unwrap_or(false))
        .collect();
    files.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
    });
    let mut removed = 0;
    while files.len() > keep {
        let path = files.remove(0);
        if std::fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn write_world_note(path: &Path, content: &str) -> Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(content.as_bytes())?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackup {
    pub file_name: String,
    pub path: String,
    pub size: u64,
    pub modified: i64,
    pub automatic: bool,
}

pub fn list_backups(instance: &Instance, paths: &Paths) -> Result<Vec<WorldBackup>> {
    let dir = backups_dir(instance, paths);
    std::fs::create_dir_all(&dir)?;
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(result);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().map(|ext| ext != "zip").unwrap_or(true) {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        let metadata = entry.metadata().ok();
        let modified = metadata
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);
        result.push(WorldBackup {
            automatic: file_name.starts_with("auto-"),
            file_name,
            path: path.to_string_lossy().to_string(),
            size: metadata.map(|meta| meta.len()).unwrap_or(0),
            modified,
        });
    }
    result.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(result)
}

pub fn restore_backup(instance: &Instance, paths: &Paths, file_name: &str) -> Result<usize> {
    let backup = backups_dir(instance, paths).join(file_name);
    if !backup.is_file() {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    let saves = saves_dir(instance, paths);
    std::fs::create_dir_all(&saves)?;

    let file = std::fs::File::open(&backup)?;
    let mut archive = zip::ZipArchive::new(file)?;

    let mut roots: Vec<String> = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        if let Some(first) = name.components().next() {
            let root = first.as_os_str().to_string_lossy().to_string();
            if !root.is_empty() && !roots.contains(&root) {
                roots.push(root);
            }
        }
    }
    drop(archive);

    for root in &roots {
        let target = paths.safe_join(&saves, root)?;
        if target.is_dir() {
            std::fs::remove_dir_all(&target)
                .map_err(|e| AppError::io("Не удалось заменить существующий мир", e))?;
        }
    }

    let file = std::fs::File::open(&backup)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut restored = 0usize;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let target = paths.safe_join(&saves, &name.to_string_lossy())?;
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut output = std::fs::File::create(&target)?;
        std::io::copy(&mut entry, &mut output)?;
        restored += 1;
    }
    Ok(restored)
}

pub fn delete_backup(instance: &Instance, paths: &Paths, file_name: &str) -> Result<()> {
    let dir = backups_dir(instance, paths);
    let target = paths.safe_join(&dir, file_name)?;
    if !target.is_file() || target.extension().map(|ext| ext != "zip").unwrap_or(true) {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    std::fs::remove_file(&target)
        .map_err(|e| AppError::io("Не удалось удалить резервную копию", e))?;
    Ok(())
}
