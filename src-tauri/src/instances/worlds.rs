
use crate::error::{AppError, Result};
use crate::instances::{backups_dir, saves_dir, Instance};
use crate::minecraft::nbt::{self, NbtValue};
use crate::state::paths::Paths;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_ARCHIVE_ENTRIES: usize = 200_000;
const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldEntry {
    pub folder: String,
    pub name: String,
    pub size: u64,
    pub last_played: Option<i64>,
    pub last_modified: i64,
    pub game_mode: Option<String>,
    pub difficulty: Option<String>,
    pub hardcore: bool,
    pub cheats: bool,
    pub version: Option<String>,
    pub seed: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldEdit {
    pub name: String,
    pub game_mode: String,
    pub difficulty: String,
    pub cheats: bool,
    #[serde(default)]
    pub hardcore: Option<bool>,
}

#[derive(Default)]
struct WorldMeta {
    name: Option<String>,
    last_played: Option<i64>,
    game_mode: Option<String>,
    difficulty: Option<String>,
    hardcore: bool,
    cheats: bool,
    version: Option<String>,
    seed: Option<String>,
}

fn read_world_meta(level_dat: &Path) -> WorldMeta {
    let Ok(root) = nbt::read_nbt_file(level_dat) else {
        return WorldMeta::default();
    };
    let Some(data) = root.get("Data") else {
        return WorldMeta::default();
    };
    let name = data
        .get_str("LevelName")
        .map(|name| name.to_string())
        .filter(|name| !name.trim().is_empty());
    let last_played = data.get_i64("LastPlayed");
    let game_mode = data
        .get("GameType")
        .and_then(|value| value.as_i64())
        .map(|value| match value {
            1 => "creative",
            2 => "adventure",
            3 => "spectator",
            _ => "survival",
        })
        .map(|value| value.to_string());
    let difficulty = data
        .get("Difficulty")
        .and_then(|value| value.as_i64())
        .map(|value| match value {
            0 => "peaceful",
            1 => "easy",
            2 => "normal",
            _ => "hard",
        })
        .map(|value| value.to_string());
    let hardcore = data
        .get("hardcore")
        .and_then(|value| value.as_i64())
        .map(|value| value != 0)
        .unwrap_or(false);
    let cheats = data
        .get("allowCommands")
        .and_then(|value| value.as_i64())
        .map(|value| value != 0)
        .unwrap_or(false);
    let version = data
        .get("Version")
        .and_then(|value| value.get_str("Name"))
        .or_else(|| data.get_str("VersionId"))
        .map(|value| value.to_string())
        .filter(|value| !value.trim().is_empty());
    let seed = data
        .get("WorldGenSettings")
        .and_then(|value| value.get_i64("seed"))
        .or_else(|| data.get("RandomSeed").and_then(|value| value.as_i64()))
        .map(|value| value.to_string());
    WorldMeta {
        name,
        last_played,
        game_mode,
        difficulty,
        hardcore,
        cheats,
        version,
        seed,
    }
}

fn build_entry(saves: &Path, folder: &str) -> Option<WorldEntry> {
    let path = saves.join(folder);
    if !path.is_dir() {
        return None;
    }
    let level_dat = path.join("level.dat");
    let meta = read_world_meta(&level_dat);
    let last_modified = std::fs::metadata(&path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let icon_path = path.join("icon.png");
    let icon = if icon_path.is_file() {
        Some(icon_path.to_string_lossy().to_string())
    } else {
        None
    };
    Some(WorldEntry {
        folder: folder.to_string(),
        name: meta.name.unwrap_or_else(|| folder.to_string()),
        size: dir_size(&path),
        last_played: meta.last_played,
        last_modified,
        game_mode: meta.game_mode,
        difficulty: meta.difficulty,
        hardcore: meta.hardcore,
        cheats: meta.cheats,
        version: meta.version,
        seed: meta.seed,
        icon,
    })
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
        if let Some(world) = build_entry(&dir, &folder) {
            result.push(world);
        }
    }
    result.sort_by(|a, b| b.last_modified.cmp(&a.last_modified));
    Ok(result)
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

fn is_ignored_entry(name: &str) -> bool {
    name.eq_ignore_ascii_case("session.lock")
}

fn normalized_zip_entry(path: &Path) -> Option<String> {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut parts = Vec::new();
    for part in raw.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        parts.push(part);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn write_zip_atomic<F>(target: &Path, populate: F) -> Result<()>
where
    F: FnOnce(&mut zip::ZipWriter<std::fs::File>, zip::write::SimpleFileOptions) -> Result<()>,
{
    let parent = target
        .parent()
        .ok_or_else(|| AppError::new("backup", "Некорректный путь резервной копии"))?;
    std::fs::create_dir_all(parent)?;
    let base = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("archive.zip");
    let temp = parent.join(format!(".{base}.{}.part", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let file = std::fs::File::create(&temp)?;
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        populate(&mut zip, options)?;
        let file = zip.finish()?;
        let _ = file.sync_all();
        Ok(())
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(error) = replace_file(&temp, target) {
        let _ = std::fs::remove_file(&temp);
        return Err(AppError::io("Не удалось сохранить архив", error));
    }
    Ok(())
}

fn replace_file(temp: &Path, target: &Path) -> std::io::Result<()> {
    if !target.exists() {
        return std::fs::rename(temp, target);
    }
    let old = target.with_file_name(format!(
        ".{}.{}.old",
        target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("archive"),
        uuid::Uuid::new_v4()
    ));
    std::fs::rename(target, &old)?;
    match std::fs::rename(temp, target) {
        Ok(()) => {
            let _ = std::fs::remove_file(&old);
            Ok(())
        }
        Err(error) => {
            let _ = std::fs::rename(&old, target);
            Err(error)
        }
    }
}

fn copy_zip_entry<R: Read>(reader: &mut R, target: &Path, remaining: &mut u64) -> Result<u64> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::File::create(target)?;
    let mut buffer = [0u8; 128 * 1024];
    let mut written = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        if read as u64 > *remaining {
            return Err(AppError::new(
                "world_import",
                "Архив мира слишком большой",
            ));
        }
        *remaining -= read as u64;
        file.write_all(&buffer[..read])?;
        written += read as u64;
    }
    Ok(written)
}

pub fn backup_world(instance: &Instance, paths: &Paths, folder: &str) -> Result<String> {
    let saves = saves_dir(instance, paths);
    let source = paths.safe_join(&saves, folder)?;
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
    write_zip_atomic(&target, |zip, options| {
        add_dir_to_zip(zip, &source, folder, options)
    })?;
    Ok(target.to_string_lossy().to_string())
}

fn backup_before_edit(instance: &Instance, paths: &Paths, folder: &str) -> Result<String> {
    backup_world(instance, paths, folder)
}

fn add_dir_to_zip(
    zip: &mut zip::ZipWriter<std::fs::File>,
    source: &Path,
    prefix: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(source)?.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if is_ignored_entry(&name) {
            continue;
        }
        let zip_name = format!("{prefix}/{name}");
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            zip.add_directory(format!("{zip_name}/"), options)?;
            add_dir_to_zip(zip, &path, &zip_name, options)?;
        } else if file_type.is_file() {
            let Ok(mut file) = std::fs::File::open(&path) else {
                tracing::warn!("Пропущен недоступный файл мира: {}", path.display());
                continue;
            };
            zip.start_file(zip_name, options)?;
            std::io::copy(&mut file, zip).map_err(|error| {
                AppError::io(format!("Не удалось добавить файл {name}"), error)
            })?;
        }
    }
    Ok(())
}

pub fn backup_all_worlds(instance: &Instance, paths: &Paths) -> Result<Option<String>> {
    let saves = saves_dir(instance, paths);
    if !saves.is_dir() {
        return Ok(None);
    }
    let has_worlds = std::fs::read_dir(&saves)?.flatten().any(|entry| {
        entry.path().is_dir()
            && !entry.file_name().to_string_lossy().starts_with('.')
    });
    if !has_worlds {
        return Ok(None);
    }
    let backups = backups_dir(instance, paths);
    std::fs::create_dir_all(&backups)?;
    let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let target = backups.join(format!("auto-saves-{timestamp}.zip"));
    write_zip_atomic(&target, |zip, options| {
        add_dir_to_zip(zip, &saves, "saves", options)
    })?;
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

pub fn update_world(
    instance: &Instance,
    paths: &Paths,
    folder: &str,
    edit: &WorldEdit,
) -> Result<WorldEntry> {
    let saves = saves_dir(instance, paths);
    let world_dir = paths.safe_join(&saves, folder)?;
    if !world_dir.is_dir() {
        return Err(AppError::not_found("Мир не найден"));
    }
    let level_dat = world_dir.join("level.dat");
    if !level_dat.is_file() {
        return Err(AppError::new("world", "В мире нет файла level.dat"));
    }
    let name = edit.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::new(
            "world_name",
            "Название мира должно быть от 1 до 80 символов",
        ));
    }
    let game_mode = match edit.game_mode.to_lowercase().as_str() {
        "survival" | "0" => 0i32,
        "creative" | "1" => 1i32,
        "adventure" | "2" => 2i32,
        "spectator" | "3" => 3i32,
        other => {
            return Err(AppError::new(
                "world_mode",
                format!("Неизвестный режим игры: {other}"),
            ));
        }
    };
    let difficulty = match edit.difficulty.to_lowercase().as_str() {
        "peaceful" | "0" => 0i8,
        "easy" | "1" => 1i8,
        "normal" | "2" => 2i8,
        "hard" | "3" => 3i8,
        other => {
            return Err(AppError::new(
                "world_difficulty",
                format!("Неизвестная сложность: {other}"),
            ));
        }
    };

    backup_before_edit(instance, paths, folder)?;

    let mut root = nbt::read_nbt_file(&level_dat)?;
    let Some(data) = root_data_mut(&mut root) else {
        return Err(AppError::new("world", "Файл level.dat повреждён"));
    };
    data.insert(
        "LevelName".into(),
        NbtValue::String(name.to_string()),
    );
    data.insert("GameType".into(), NbtValue::Int(game_mode));
    data.insert("Difficulty".into(), NbtValue::Byte(difficulty));
    data.insert(
        "allowCommands".into(),
        NbtValue::Byte(if edit.cheats { 1 } else { 0 }),
    );
    if let Some(hardcore) = edit.hardcore {
        data.insert(
            "hardcore".into(),
            NbtValue::Byte(if hardcore { 1 } else { 0 }),
        );
    }
    let temp = world_dir.join("level.dat.lunex-tmp");
    nbt::write_nbt_file(&temp, &root)?;
    std::fs::copy(&temp, &level_dat)
        .map_err(|e| AppError::io("Не удалось сохранить level.dat", e))?;
    let _ = std::fs::remove_file(&temp);
    build_entry(&saves, folder).ok_or_else(|| AppError::new("world", "Мир не найден"))
}

fn root_data_mut(root: &mut NbtValue) -> Option<&mut BTreeMap<String, NbtValue>> {
    let NbtValue::Compound(map) = root else {
        return None;
    };
    let data = map.get_mut("Data")?;
    let NbtValue::Compound(data_map) = data else {
        return None;
    };
    Some(data_map)
}

fn unique_folder(saves: &Path, base: &str) -> String {
    let clean: String = base
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '-' || ch == '_' || ch == ' ' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let clean = clean.trim().trim_matches('.').trim().to_string();
    let clean = if clean.is_empty() {
        "world".to_string()
    } else {
        clean
    };
    let mut candidate = format!("{clean}-copy");
    let mut index = 2;
    while saves.join(&candidate).exists() {
        candidate = format!("{clean}-copy-{index}");
        index += 1;
    }
    candidate
}

fn copy_dir_recursive(source: &Path, target: &Path) -> Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &destination)?;
        } else {
            std::fs::copy(&path, &destination)
                .map_err(|e| AppError::io("Не удалось скопировать мир", e))?;
        }
    }
    Ok(())
}

pub fn duplicate_world(instance: &Instance, paths: &Paths, folder: &str) -> Result<WorldEntry> {
    let saves = saves_dir(instance, paths);
    let source = paths.safe_join(&saves, folder)?;
    if !source.is_dir() {
        return Err(AppError::not_found("Мир не найден"));
    }
    std::fs::create_dir_all(&saves)?;
    let target_folder = unique_folder(&saves, folder);
    copy_dir_recursive(&source, &saves.join(&target_folder))?;
    build_entry(&saves, &target_folder).ok_or_else(|| AppError::new("world", "Мир не найден"))
}

pub fn rename_world_folder(
    instance: &Instance,
    paths: &Paths,
    folder: &str,
    new_folder: &str,
) -> Result<WorldEntry> {
    let saves = saves_dir(instance, paths);
    let source = paths.safe_join(&saves, folder)?;
    if !source.is_dir() {
        return Err(AppError::not_found("Мир не найден"));
    }
    let new_name = new_folder.trim();
    if new_name.is_empty() || new_name.chars().count() > 64 {
        return Err(AppError::new(
            "world_folder",
            "Имя папки должно быть от 1 до 64 символов",
        ));
    }
    if new_name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || new_name == "."
        || new_name == ".."
        || new_name.starts_with('.')
    {
        return Err(AppError::new(
            "world_folder",
            "Недопустимое имя папки мира",
        ));
    }
    let target = paths.safe_join(&saves, new_name)?;
    if target.exists() {
        return Err(AppError::new("world_folder", "Папка с таким именем уже существует"));
    }
    std::fs::rename(&source, &target)
        .map_err(|e| AppError::io("Не удалось переименовать папку мира", e))?;
    build_entry(&saves, new_name).ok_or_else(|| AppError::new("world", "Мир не найден"))
}

pub fn export_world(
    instance: &Instance,
    paths: &Paths,
    folder: &str,
    destination: &str,
) -> Result<String> {
    let saves = saves_dir(instance, paths);
    let source = paths.safe_join(&saves, folder)?;
    if !source.is_dir() {
        return Err(AppError::not_found("Мир не найден"));
    }
    let target = PathBuf::from(destination);
    write_zip_atomic(&target, |zip, options| {
        add_dir_to_zip(zip, &source, folder, options)
    })?;
    Ok(target.to_string_lossy().to_string())
}

pub fn import_world(
    instance: &Instance,
    paths: &Paths,
    source_path: &str,
) -> Result<WorldEntry> {
    let source = Path::new(source_path);
    if !source.is_file() {
        return Err(AppError::not_found("Архив мира не найден"));
    }
    let saves = saves_dir(instance, paths);
    std::fs::create_dir_all(&saves)?;
    let file = std::fs::File::open(source)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| AppError::new("world_import", format!("Не удалось открыть ZIP: {e}")))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(AppError::new("world_import", "Архив мира слишком большой"));
    }

    let mut entries: Vec<(String, bool)> = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let Some(normalized) = normalized_zip_entry(&name) else {
            continue;
        };
        entries.push((normalized, entry.is_dir()));
    }
    if entries.is_empty() {
        return Err(AppError::new("world_import", "Архив мира пуст"));
    }

    let mut roots = BTreeSet::new();
    let mut has_level = false;
    for (name, _) in &entries {
        if let Some((first, _)) = name.split_once('/') {
            roots.insert(first.to_string());
        } else {
            roots.insert(String::new());
        }
        if name.ends_with("/level.dat") && name.matches('/').count() == 1 {
            has_level = true;
        }
    }
    let single_root = if roots.len() == 1 {
        roots.iter().next().cloned().filter(|root| !root.is_empty())
    } else {
        None
    };
    let world_root = single_root.filter(|_| has_level);
    let base_name = if let Some(root) = &world_root {
        root.clone()
    } else {
        source
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| "world".into())
    };
    let target_folder = if saves.join(&base_name).exists() {
        unique_folder(&saves, &base_name)
    } else {
        let clean: String = base_name
            .chars()
            .map(|ch| {
                if ch.is_alphanumeric() || ch == '-' || ch == '_' || ch == ' ' {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        let clean = clean.trim().to_string();
        if clean.is_empty() {
            unique_folder(&saves, "world")
        } else {
            clean
        }
    };
    if saves.join(&target_folder).exists() {
        return Err(AppError::new("world_import", "Не удалось подобрать имя папки мира"));
    }

    let staging = saves.join(format!(".lunex-import-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&staging)?;
    let extraction = (|| -> Result<usize> {
        let mut remaining = MAX_ARCHIVE_BYTES;
        let mut extracted = 0usize;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            let Some(name) = entry.enclosed_name() else {
                continue;
            };
            let Some(normalized) = normalized_zip_entry(&name) else {
                continue;
            };
            let relative_inside = if let Some(root) = &world_root {
                match normalized.strip_prefix(&format!("{root}/")) {
                    Some(rest) if !rest.is_empty() => rest.to_string(),
                    _ => continue,
                }
            } else {
                normalized
            };
            if relative_inside
                .rsplit('/')
                .next()
                .map(is_ignored_entry)
                .unwrap_or(false)
            {
                continue;
            }
            let target = paths.safe_join(&staging, &relative_inside)?;
            if entry.is_dir() {
                std::fs::create_dir_all(&target)?;
                continue;
            }
            copy_zip_entry(&mut entry, &target, &mut remaining)?;
            extracted += 1;
        }
        if extracted == 0 {
            return Err(AppError::new("world_import", "В архиве нет файлов мира"));
        }
        Ok(extracted)
    })();
    if let Err(error) = extraction {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error);
    }
    let final_path = saves.join(&target_folder);
    if let Err(error) = std::fs::rename(&staging, &final_path) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(AppError::io("Не удалось сохранить импортированный мир", error));
    }
    build_entry(&saves, &target_folder)
        .ok_or_else(|| AppError::new("world_import", "Архив не содержит корректный мир"))
}

pub fn set_world_icon(
    instance: &Instance,
    paths: &Paths,
    folder: &str,
    source_path: &str,
) -> Result<WorldEntry> {
    let saves = saves_dir(instance, paths);
    let world_dir = paths.safe_join(&saves, folder)?;
    if !world_dir.is_dir() {
        return Err(AppError::not_found("Мир не найден"));
    }
    let source = Path::new(source_path);
    if !source.is_file() {
        return Err(AppError::not_found("Изображение не найдено"));
    }
    let extension = source
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !["png", "jpg", "jpeg"].contains(&extension.as_str()) {
        return Err(AppError::new(
            "icon_format",
            "Иконка должна быть PNG или JPG",
        ));
    }
    let metadata = std::fs::metadata(source)?;
    if metadata.len() > 8 * 1024 * 1024 {
        return Err(AppError::new("icon_size", "Иконка больше 8 МБ"));
    }
    let image = image::open(source).map_err(|e| {
        AppError::new(
            "icon_format",
            format!("Не удалось открыть изображение: {e}"),
        )
    })?;
    let image = if image.width() > 512 || image.height() > 512 {
        image.thumbnail(512, 512)
    } else {
        image
    };
    image
        .save(world_dir.join("icon.png"))
        .map_err(|e| AppError::io("Не удалось сохранить иконку мира", e))?;
    build_entry(&saves, folder).ok_or_else(|| AppError::new("world", "Мир не найден"))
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
    let dir = backups_dir(instance, paths);
    let backup = paths.safe_join(&dir, file_name)?;
    if !backup.is_file() {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    let saves = saves_dir(instance, paths);
    std::fs::create_dir_all(&saves)?;

    let file = std::fs::File::open(&backup)?;
    let mut archive = zip::ZipArchive::new(file)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(AppError::new("backup", "Архив резервной копии слишком большой"));
    }

    let mut raw_entries: Vec<(usize, String, bool)> = Vec::new();
    let mut all_start_with_saves = true;
    let mut has_saves_world = false;
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let Some(normalized) = normalized_zip_entry(&name) else {
            continue;
        };
        if normalized.split('/').next() != Some("saves") {
            all_start_with_saves = false;
        } else if normalized
            .strip_prefix("saves/")
            .map(|rest| rest.contains('/'))
            .unwrap_or(false)
        {
            has_saves_world = true;
        }
        raw_entries.push((index, normalized, entry.is_dir()));
    }
    if raw_entries.is_empty() {
        return Err(AppError::new("backup", "Архив резервной копии пуст"));
    }
    let strip_saves = all_start_with_saves && has_saves_world;
    let fallback_name = Path::new(file_name)
        .file_stem()
        .map(|stem| {
            let raw = stem.to_string_lossy();
            let trimmed = raw.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
            let cleaned: String = trimmed
                .chars()
                .map(|ch| {
                    if ch.is_alphanumeric() || ch == '-' || ch == '_' || ch == ' ' {
                        ch
                    } else {
                        '_'
                    }
                })
                .collect();
            let cleaned = cleaned.trim().to_string();
            if cleaned.is_empty() {
                "restored-world".to_string()
            } else {
                cleaned
            }
        })
        .unwrap_or_else(|| "restored-world".into());

    let mut planned: Vec<(usize, String, bool)> = Vec::new();
    let mut roots = BTreeSet::new();
    for (index, normalized, is_dir) in raw_entries {
        let rel = if strip_saves {
            normalized
                .strip_prefix("saves/")
                .unwrap_or_default()
                .to_string()
        } else {
            normalized
        };
        if rel.is_empty() {
            continue;
        }
        let rel = if rel.contains('/') {
            rel
        } else {
            format!("{fallback_name}/{rel}")
        };
        if rel
            .rsplit('/')
            .next()
            .map(is_ignored_entry)
            .unwrap_or(false)
        {
            continue;
        }
        if let Some((root, _)) = rel.split_once('/') {
            roots.insert(root.to_string());
        }
        planned.push((index, rel, is_dir));
    }
    if roots.is_empty() || !planned.iter().any(|(_, _, is_dir)| !*is_dir) {
        return Err(AppError::new("backup", "Архив резервной копии пуст"));
    }

    let staging = saves.join(format!(".lunex-restore-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&staging)?;
    let extraction = (|| -> Result<usize> {
        let mut remaining = MAX_ARCHIVE_BYTES;
        let mut restored = 0usize;
        for (index, rel, is_dir) in &planned {
            let mut entry = archive.by_index(*index)?;
            let target = paths.safe_join(&staging, rel)?;
            if *is_dir {
                std::fs::create_dir_all(&target)?;
                continue;
            }
            copy_zip_entry(&mut entry, &target, &mut remaining)?;
            restored += 1;
        }
        if restored == 0 {
            return Err(AppError::new("backup", "В архиве нет файлов мира"));
        }
        Ok(restored)
    })();
    let restored = match extraction {
        Ok(count) => count,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(error);
        }
    };

    let trash = saves.join(format!(".lunex-restore-old-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&trash)?;
    let roots: Vec<String> = roots.into_iter().collect();
    let mut moved_old: Vec<String> = Vec::new();
    let mut placed_new: Vec<String> = Vec::new();
    let swap = (|| -> Result<()> {
        for root in &roots {
            let target = paths.safe_join(&saves, root)?;
            if target.exists() {
                std::fs::rename(&target, trash.join(root))
                    .map_err(|e| AppError::io("Не удалось заменить существующий мир", e))?;
                moved_old.push(root.clone());
            }
        }
        for root in &roots {
            let staged = paths.safe_join(&staging, root)?;
            if !staged.exists() {
                continue;
            }
            let target = paths.safe_join(&saves, root)?;
            std::fs::rename(&staged, &target)
                .map_err(|e| AppError::io("Не удалось восстановить мир", e))?;
            placed_new.push(root.clone());
        }
        Ok(())
    })();
    if let Err(error) = swap {
        for root in &placed_new {
            if let Ok(path) = paths.safe_join(&saves, root) {
                let _ = std::fs::remove_dir_all(path);
            }
        }
        for root in &moved_old {
            if let (Ok(from), Ok(to)) =
                (paths.safe_join(&trash, root), paths.safe_join(&saves, root))
            {
                let _ = std::fs::rename(from, to);
            }
        }
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_dir_all(&trash);
        return Err(error);
    }
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&trash);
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldStatEntry {
    pub id: String,
    pub name: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldStats {
    pub blocks_mined: u64,
    pub mobs_killed: u64,
    pub deaths: u64,
    pub distance_meters: f64,
    pub play_time_seconds: u64,
    pub top_mined: Vec<WorldStatEntry>,
    pub top_killed: Vec<WorldStatEntry>,
    pub has_stats: bool,
}

impl Default for WorldStats {
    fn default() -> Self {
        Self {
            blocks_mined: 0,
            mobs_killed: 0,
            deaths: 0,
            distance_meters: 0.0,
            play_time_seconds: 0,
            top_mined: Vec::new(),
            top_killed: Vec::new(),
            has_stats: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldAdvancement {
    pub id: String,
    pub title: String,
    pub category: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldDetails {
    pub world: WorldEntry,
    pub stats: WorldStats,
    pub advancements: Vec<WorldAdvancement>,
    pub advancement_total: usize,
    pub advancement_completed: usize,
}

fn newest_json(dir: &Path) -> Option<PathBuf> {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().map(|ext| ext != "json").unwrap_or(true) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        files.push((modified, path));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files.pop().map(|(_, path)| path)
}

fn humanize_id(id: &str) -> String {
    let path = id.split(':').nth(1).unwrap_or(id);
    let tail = path.rsplit('/').next().unwrap_or(path);
    let text = tail.replace(['_', '-'], " ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => {
            let mut result = first.to_uppercase().to_string();
            result.extend(chars);
            result
        }
        None => id.to_string(),
    }
}

fn value_as_u64(value: &serde_json::Value) -> u64 {
    value
        .as_u64()
        .or_else(|| value.as_i64().map(|v| v.max(0) as u64))
        .or_else(|| value.as_f64().map(|v| v.max(0.0) as u64))
        .unwrap_or(0)
}

fn namespaced<'a>(
    map: &'a serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Option<&'a serde_json::Value> {
    map.get(&format!("minecraft:{key}")).or_else(|| map.get(key))
}

fn collect_stat_map(
    map: Option<&serde_json::Value>,
    top: &mut Vec<WorldStatEntry>,
) -> u64 {
    let Some(object) = map.and_then(|value| value.as_object()) else {
        return 0;
    };
    let mut total = 0u64;
    for (id, value) in object {
        let count = value_as_u64(value);
        total = total.saturating_add(count);
        if count > 0 {
            top.push(WorldStatEntry {
                id: id.clone(),
                name: humanize_id(id),
                count,
            });
        }
    }
    top.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    top.truncate(12);
    total
}

fn read_world_stats(world_dir: &Path) -> WorldStats {
    let Some(stat_file) = newest_json(&world_dir.join("stats")) else {
        return WorldStats::default();
    };
    let Ok(raw) = std::fs::read_to_string(&stat_file) else {
        return WorldStats::default();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return WorldStats::default();
    };
    let stats = value.get("stats").unwrap_or(&value);
    let mut result = WorldStats {
        has_stats: true,
        ..WorldStats::default()
    };
    result.blocks_mined = collect_stat_map(stats.get("minecraft:mined").or_else(|| stats.get("mined")), &mut result.top_mined);
    result.mobs_killed = collect_stat_map(stats.get("minecraft:killed").or_else(|| stats.get("killed")), &mut result.top_killed);
    if let Some(custom) = stats
        .get("minecraft:custom")
        .or_else(|| stats.get("custom"))
        .and_then(|value| value.as_object())
    {
        result.deaths = namespaced(custom, "deaths").map(value_as_u64).unwrap_or(0);
        let ticks = namespaced(custom, "play_time")
            .or_else(|| namespaced(custom, "play_one_minute"))
            .map(value_as_u64)
            .unwrap_or(0);
        result.play_time_seconds = ticks / 20;
        let cm = [
            "walk_one_cm",
            "sprint_one_cm",
            "crouch_one_cm",
            "swim_one_cm",
            "walk_on_water_one_cm",
            "walk_under_water_one_cm",
        ]
        .iter()
        .filter_map(|key| namespaced(custom, key).map(value_as_u64))
        .fold(0u64, |total, value| total.saturating_add(value));
        result.distance_meters = (cm as f64) / 100.0;
    }
    result
}

fn read_world_advancements(world_dir: &Path) -> Vec<WorldAdvancement> {
    let Some(file) = newest_json(&world_dir.join("advancements")) else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(&file) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    let Some(map) = value.as_object() else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for (id, entry) in map {
        let Some(done) = entry.get("done").and_then(|item| item.as_bool()) else {
            continue;
        };
        let path = id.split(':').nth(1).unwrap_or(id);
        let category = path
            .split_once('/')
            .map(|(first, _)| first.to_string())
            .unwrap_or_else(|| "general".to_string());
        result.push(WorldAdvancement {
            id: id.clone(),
            title: humanize_id(id),
            category,
            done,
        });
    }
    result.sort_by(|a, b| {
        a.category
            .cmp(&b.category)
            .then_with(|| a.title.cmp(&b.title))
    });
    result
}

pub fn get_world_details(
    instance: &Instance,
    paths: &Paths,
    folder: &str,
) -> Result<WorldDetails> {
    let saves = saves_dir(instance, paths);
    let world_dir = paths.safe_join(&saves, folder)?;
    let world = build_entry(&saves, folder).ok_or_else(|| AppError::not_found("Мир не найден"))?;
    let stats = read_world_stats(&world_dir);
    let advancements = read_world_advancements(&world_dir);
    let total = advancements.len();
    let completed = advancements.iter().filter(|item| item.done).count();
    Ok(WorldDetails {
        world,
        stats,
        advancements,
        advancement_total: total,
        advancement_completed: completed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instances::{InstanceSettings, LoaderInfo};

    fn temp_instance() -> (Instance, Paths) {
        let root = std::env::temp_dir().join(format!("lunex-worlds-{}", uuid::Uuid::new_v4()));
        let paths = Paths::new(root);
        paths.ensure().unwrap();
        let instance = Instance {
            id: "test".into(),
            name: "Test".into(),
            icon: None,
            game_version: "1.21.1".into(),
            loader: LoaderInfo {
                kind: "fabric".into(),
                version: "0.16.0".into(),
            },
            version_id: "1.21.1-fabric".into(),
            group: None,
            created_at: 0,
            last_played: None,
            play_time_secs: 0,
            settings: InstanceSettings::default(),
        };
        (instance, paths)
    }

    fn write_test_world(paths: &Paths, instance: &Instance) -> PathBuf {
        let dir = saves_dir(instance, paths).join("TestWorld");
        std::fs::create_dir_all(dir.join("stats")).unwrap();
        std::fs::create_dir_all(dir.join("advancements")).unwrap();
        let data = NbtValue::compound([
            ("LevelName", NbtValue::String("Test World".into())),
            ("GameType", NbtValue::Int(0)),
            ("Difficulty", NbtValue::Byte(2)),
            ("hardcore", NbtValue::Byte(0)),
            ("allowCommands", NbtValue::Byte(0)),
            ("LastPlayed", NbtValue::Long(1_700_000_000_000)),
            ("Version", NbtValue::compound([(
                "Name",
                NbtValue::String("1.21.1".into()),
            )])),
            ("WorldGenSettings", NbtValue::compound([("seed", NbtValue::Long(12345))])),
        ]);
        let root = NbtValue::compound([("Data", data)]);
        nbt::write_nbt_file(&dir.join("level.dat"), &root).unwrap();
        std::fs::write(
            dir.join("stats").join("00000000-0000-0000-0000-000000000000.json"),
            r#"{"stats":{"minecraft:mined":{"minecraft:stone":10,"minecraft:dirt":3},"minecraft:killed":{"minecraft:zombie":4},"minecraft:custom":{"minecraft:deaths":2,"minecraft:walk_one_cm":25000,"minecraft:play_time":2400}}}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("advancements").join("00000000-0000-0000-0000-000000000000.json"),
            r#"{"minecraft:story/mine_stone":{"done":true},"minecraft:story/enter_the_nether":{"done":false}}"#,
        )
        .unwrap();
        dir
    }

    #[test]
    fn lists_edits_duplicates_and_reads_stats() {
        let (instance, paths) = temp_instance();
        write_test_world(&paths, &instance);
        let worlds = list_worlds(&instance, &paths).unwrap();
        assert_eq!(worlds.len(), 1);
        let world = &worlds[0];
        assert_eq!(world.name, "Test World");
        assert_eq!(world.difficulty.as_deref(), Some("normal"));
        assert!(!world.cheats);
        assert_eq!(world.version.as_deref(), Some("1.21.1"));
        assert_eq!(world.seed.as_deref(), Some("12345"));

        let edited = update_world(
            &instance,
            &paths,
            "TestWorld",
            &WorldEdit {
                name: "New Name".into(),
                game_mode: "creative".into(),
                difficulty: "hard".into(),
                cheats: true,
                hardcore: Some(false),
            },
        )
        .unwrap();
        assert_eq!(edited.name, "New Name");
        assert_eq!(edited.game_mode.as_deref(), Some("creative"));
        assert_eq!(edited.difficulty.as_deref(), Some("hard"));
        assert!(edited.cheats);

        let copy = duplicate_world(&instance, &paths, "TestWorld").unwrap();
        assert_eq!(copy.folder, "TestWorld-copy");
        assert_eq!(copy.name, "New Name");

        let details = get_world_details(&instance, &paths, "TestWorld").unwrap();
        assert_eq!(details.stats.blocks_mined, 13);
        assert_eq!(details.stats.mobs_killed, 4);
        assert_eq!(details.stats.deaths, 2);
        assert!((details.stats.distance_meters - 250.0).abs() < 0.01);
        assert_eq!(details.stats.play_time_seconds, 120);
        assert_eq!(details.advancement_total, 2);
        assert_eq!(details.advancement_completed, 1);

        let renamed = rename_world_folder(&instance, &paths, "TestWorld-copy", "Renamed").unwrap();
        assert_eq!(renamed.folder, "Renamed");

        let export = paths.root.join("export.zip");
        export_world(&instance, &paths, "Renamed", &export.to_string_lossy()).unwrap();
        delete_world(&instance, &paths, "Renamed").unwrap();
        let imported = import_world(&instance, &paths, &export.to_string_lossy()).unwrap();
        assert_eq!(imported.folder, "Renamed");
        assert_eq!(imported.name, "New Name");
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    fn zip_names(path: &Path) -> Vec<String> {
        let file = std::fs::File::open(path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut names = Vec::new();
        for index in 0..archive.len() {
            names.push(archive.by_index(index).unwrap().name().to_string());
        }
        names.sort();
        names
    }

    fn zip_entry_text(path: &Path, name: &str) -> String {
        let file = std::fs::File::open(path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut entry = archive.by_name(name).unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
        text
    }

    #[test]
    fn backup_skips_session_lock_and_restore_replaces_world() {
        let (instance, paths) = temp_instance();
        let dir = write_test_world(&paths, &instance);
        std::fs::write(dir.join("session.lock"), b"locked").unwrap();
        std::fs::write(dir.join("marker.txt"), b"original").unwrap();

        let backup = backup_world(&instance, &paths, "TestWorld").unwrap();
        let backup_path = PathBuf::from(&backup);
        let names = zip_names(&backup_path);
        assert!(names.iter().any(|name| name == "TestWorld/level.dat"));
        assert!(names.iter().any(|name| name == "TestWorld/marker.txt"));
        assert!(!names.iter().any(|name| name.ends_with("session.lock")));

        std::fs::write(dir.join("marker.txt"), b"changed").unwrap();
        std::fs::write(dir.join("extra.txt"), b"extra").unwrap();
        let file_name = backup_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let restored = restore_backup(&instance, &paths, &file_name).unwrap();
        assert!(restored >= 4);

        let world_dir = saves_dir(&instance, &paths).join("TestWorld");
        assert_eq!(
            std::fs::read(world_dir.join("marker.txt")).unwrap(),
            b"original"
        );
        assert!(!world_dir.join("extra.txt").exists());
        assert!(!world_dir.join("session.lock").exists());
        assert!(world_dir.join("level.dat").is_file());
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn auto_backup_restores_saves_layout() {
        let (instance, paths) = temp_instance();
        let dir = write_test_world(&paths, &instance);
        std::fs::write(dir.join("marker.txt"), b"before").unwrap();

        let backup = backup_all_worlds(&instance, &paths).unwrap().unwrap();
        let backup_path = PathBuf::from(&backup);
        let names = zip_names(&backup_path);
        assert!(names.iter().any(|name| name == "saves/TestWorld/level.dat"));
        let listed = list_backups(&instance, &paths).unwrap();
        assert_eq!(listed.len(), 1);
        assert!(listed[0].automatic);

        std::fs::write(dir.join("marker.txt"), b"after").unwrap();
        std::fs::write(dir.join("extra.txt"), b"extra").unwrap();
        let file_name = backup_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        restore_backup(&instance, &paths, &file_name).unwrap();

        let world_dir = saves_dir(&instance, &paths).join("TestWorld");
        assert_eq!(
            std::fs::read(world_dir.join("marker.txt")).unwrap(),
            b"before"
        );
        assert!(!world_dir.join("extra.txt").exists());
        assert!(!saves_dir(&instance, &paths).join("saves").exists());
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn corrupt_backup_preserves_existing_world() {
        let (instance, paths) = temp_instance();
        let dir = write_test_world(&paths, &instance);
        std::fs::write(dir.join("marker.txt"), b"keep").unwrap();
        let backups = backups_dir(&instance, &paths);
        std::fs::create_dir_all(&backups).unwrap();

        std::fs::write(backups.join("broken.zip"), b"not a zip archive").unwrap();
        assert!(restore_backup(&instance, &paths, "broken.zip").is_err());
        assert_eq!(
            std::fs::read(dir.join("marker.txt")).unwrap(),
            b"keep"
        );
        assert!(dir.join("level.dat").is_file());

        let crc_path = backups.join("crc.zip");
        {
            let file = std::fs::File::create(&crc_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("TestWorld/level.dat", options).unwrap();
            std::io::Write::write_all(&mut zip, b"UNIQUE_PAYLOAD_123456789")
                .unwrap();
            zip.finish().unwrap();
        }
        let needle = b"UNIQUE_PAYLOAD_123456789";
        let mut bytes = std::fs::read(&crc_path).unwrap();
        let position = bytes
            .windows(needle.len())
            .position(|window| window == needle)
            .unwrap();
        bytes[position] ^= 0xff;
        std::fs::write(&crc_path, &bytes).unwrap();
        assert!(restore_backup(&instance, &paths, "crc.zip").is_err());
        assert_eq!(
            std::fs::read(dir.join("marker.txt")).unwrap(),
            b"keep"
        );
        assert!(dir.join("level.dat").is_file());
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn export_world_replaces_existing_archive() {
        let (instance, paths) = temp_instance();
        let dir = write_test_world(&paths, &instance);
        let destination = paths.root.join("export.zip");
        std::fs::write(dir.join("marker.txt"), b"first").unwrap();
        export_world(&instance, &paths, "TestWorld", &destination.to_string_lossy()).unwrap();
        assert_eq!(
            zip_entry_text(&destination, "TestWorld/marker.txt"),
            "first"
        );

        std::fs::write(dir.join("marker.txt"), b"second").unwrap();
        export_world(&instance, &paths, "TestWorld", &destination.to_string_lossy()).unwrap();
        assert_eq!(
            zip_entry_text(&destination, "TestWorld/marker.txt"),
            "second"
        );
        let leftovers = std::fs::read_dir(&paths.root)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.ends_with(".part") || name.ends_with(".old"))
            .count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(&paths.root);
    }
}
