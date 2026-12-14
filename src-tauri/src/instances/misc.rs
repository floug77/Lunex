
use crate::error::{AppError, Result};
use crate::instances::{logs_dir, screenshots_dir, Instance};
use crate::state::paths::Paths;
use base64::Engine;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub modified: i64,
    pub is_dir: bool,
}

pub fn list_files(dir: &Path, extensions: &[&str]) -> Result<Vec<FileEntry>> {
    let mut result = Vec::new();
    if !dir.exists() {
        return Ok(result);
    }
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let is_dir = path.is_dir();
        if !is_dir {
            let matches = extensions.is_empty()
                || extensions.iter().any(|ext| {
                    name.to_lowercase()
                        .ends_with(&format!(".{}", ext.to_lowercase()))
                });
            if !matches {
                continue;
            }
        }
        let metadata = entry.metadata().ok();
        result.push(FileEntry {
            name,
            path: path.to_string_lossy().to_string(),
            size: metadata.as_ref().map(|m| m.len()).unwrap_or(0),
            modified: metadata
                .and_then(|m| m.modified().ok())
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs() as i64)
                .unwrap_or(0),
            is_dir,
        });
    }
    result.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(result)
}

pub fn list_screenshots(instance: &Instance, paths: &Paths) -> Result<Vec<FileEntry>> {
    list_files(&screenshots_dir(instance, paths), &["png", "jpg", "jpeg"])
}

/// Renders a downscaled JPEG preview of a screenshot and returns it as a data
/// URL. The path must lie inside the instance's screenshots folder.
pub fn screenshot_thumbnail(instance: &Instance, paths: &Paths, path: &str) -> Result<String> {
    let dir = screenshots_dir(instance, paths);
    let base = dir
        .canonicalize()
        .map_err(|e| AppError::io("Не удалось открыть папку скриншотов", e))?;
    let candidate = PathBuf::from(path)
        .canonicalize()
        .map_err(|e| AppError::io("Не удалось открыть скриншот", e))?;
    if !candidate.starts_with(&base) {
        return Err(AppError::new("path", "Файл не принадлежит скриншотам этой сборки"));
    }
    let metadata = std::fs::metadata(&candidate)
        .map_err(|e| AppError::io("Не удалось прочитать скриншот", e))?;
    if metadata.len() > 32 * 1024 * 1024 {
        return Err(AppError::new("image", "Скриншот слишком большой"));
    }
    let decoded = image::open(&candidate)
        .map_err(|e| AppError::new("image", format!("Не удалось декодировать скриншот: {e}")))?;
    let thumb = decoded.thumbnail(720, 720);
    let mut buffer = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buffer);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 82)
        .encode_image(&thumb)
        .map_err(|e| AppError::new("image", format!("Не удалось сжать скриншот: {e}")))?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&buffer)
    ))
}

pub fn list_logs(instance: &Instance, paths: &Paths) -> Result<Vec<FileEntry>> {
    let mut logs = list_files(&logs_dir(instance, paths), &["log", "txt", "gz"])?;
    let crash_dir = instance.game_dir(paths).join("crash-reports");
    let crashes = list_files(&crash_dir, &["txt"])?;
    for mut crash in crashes {
        crash.name = format!("crash-reports/{}", crash.name);
        logs.push(crash);
    }
    logs.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(logs)
}

pub fn read_text_tail(path: &Path, max_lines: usize) -> Result<String> {
    let metadata = std::fs::metadata(path)
        .map_err(|e| AppError::io(format!("Не удалось открыть {}", path.display()), e))?;
    if metadata.len() > 50 * 1024 * 1024 {
        return Err(AppError::new("file_too_large", "Файл слишком большой для просмотра"));
    }
    let content = std::fs::read_to_string(path)
        .map_err(|e| AppError::io(format!("Не удалось прочитать {}", path.display()), e))?;
    let lines: Vec<&str> = content.lines().collect();
    if lines.len() > max_lines {
        Ok(lines[lines.len() - max_lines..].join("\n"))
    } else {
        Ok(content)
    }
}

pub fn read_image_data_url(path: &Path) -> Result<String> {
    let metadata = std::fs::metadata(path)
        .map_err(|e| AppError::io(format!("Не удалось открыть {}", path.display()), e))?;
    if metadata.len() > 16 * 1024 * 1024 {
        return Err(AppError::new("image_too_large", "Изображение слишком большое"));
    }
    let bytes = std::fs::read(path)?;
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(b"RIFF") {
        "image/webp"
    } else {
        "application/octet-stream"
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{encoded}"))
}

pub fn delete_file(path: &Path) -> Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)?;
    } else if path.is_file() {
        std::fs::remove_file(path)?;
    } else {
        return Err(AppError::not_found("Файл не найден"));
    }
    Ok(())
}

pub fn datapacks_dir_for_world(instance: &Instance, paths: &Paths, world: &str) -> PathBuf {
    instance
        .game_dir(paths)
        .join("saves")
        .join(world)
        .join("datapacks")
}

pub fn list_datapacks(instance: &Instance, paths: &Paths, world: Option<&str>) -> Result<Vec<FileEntry>> {
    let dir = match world {
        Some(world) if !world.is_empty() => datapacks_dir_for_world(instance, paths, world),
        _ => instance.game_dir(paths).join("datapacks"),
    };
    list_files(&dir, &["zip", "jar"])
}
