
use crate::error::{AppError, Result};
use crate::state::paths::Paths;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MANIFEST: &str = "manifest.json";
const DB_NAME: &str = "lunex.db";
const DB_RESTORE: &str = "lunex.db.restore";
const SETTINGS_RESTORE: &str = "settings.restore.json";

/// Writes a portable copy of the launcher state: accounts database, settings,
/// skins, icons and per-instance metadata. World files, mods and libraries are
/// intentionally skipped so the archive stays small.
pub fn export_backup(paths: &Paths, destination: &Path) -> Result<u64> {
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(destination)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let manifest = serde_json::json!({
        "format": 1,
        "app": "lunex",
        "version": env!("CARGO_PKG_VERSION"),
        "createdAt": chrono::Utc::now().timestamp(),
        "dataDir": paths.root.to_string_lossy(),
    });
    zip.start_file(MANIFEST, options)?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;

    add_file(&mut zip, &paths.db_file(), DB_NAME, options)?;
    if let Ok(settings) = Paths::settings_file() {
        add_file(&mut zip, &settings, "settings.json", options)?;
    }
    add_dir(&mut zip, &paths.root.join("skins"), "skins", options)?;
    add_dir(&mut zip, &paths.icons(), "icons", options)?;

    if let Ok(entries) = std::fs::read_dir(paths.instances()) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let id = match entry.file_name().to_str() {
                Some(id) => id.to_string(),
                None => continue,
            };
            let meta = dir.join("instance.json");
            if meta.is_file() {
                add_file(
                    &mut zip,
                    &meta,
                    &format!("instances/{id}/instance.json"),
                    options,
                )?;
            }
        }
    }

    let file = zip.finish()?;
    Ok(file.metadata().map(|meta| meta.len()).unwrap_or(0))
}

/// Restores skins, icons and instance metadata right away, then stages the
/// database and settings for the next launch: SQLite is open while the
/// launcher runs, so it cannot be replaced underneath the live connection.
pub fn import_backup(paths: &Paths, source: &Path) -> Result<()> {
    let file = std::fs::File::open(source)
        .map_err(|error| AppError::io("Не удалось открыть архив резервной копии", error))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|error| AppError::new("backup", format!("Повреждённый архив: {error}")))?;

    let manifest = zip.by_name(MANIFEST).ok().and_then(|mut entry| {
        let mut raw = String::new();
        entry.read_to_string(&mut raw).ok()?;
        serde_json::from_str::<serde_json::Value>(&raw).ok()
    });
    let version = manifest
        .as_ref()
        .and_then(|value| value.get("version"))
        .and_then(|value| value.as_str())
        .unwrap_or("unknown");
    let data_dir = manifest
        .as_ref()
        .and_then(|value| value.get("dataDir"))
        .and_then(|value| value.as_str())
        .unwrap_or("");
    if !data_dir.is_empty() && Path::new(data_dir) != paths.root {
        tracing::info!(
            "Импорт резервной копии из другого каталога: {data_dir} → {}",
            paths.root.display()
        );
    }
    tracing::info!("Импорт резервной копии Lunex {version}");

    let settings_target = Paths::settings_file()?;
    let db_restore = paths.root.join(DB_RESTORE);
    let settings_restore = settings_target.with_file_name(SETTINGS_RESTORE);
    let mut restored_db = false;
    let mut restored_settings = false;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| AppError::new("backup", format!("Ошибка чтения архива: {error}")))?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let name = name.to_string_lossy().replace('\\', "/");
        if name == MANIFEST || entry.is_dir() {
            continue;
        }
        if name == DB_NAME {
            write_entry(&mut entry, &db_restore)?;
            restored_db = true;
        } else if name == "settings.json" {
            write_entry(&mut entry, &settings_restore)?;
            restored_settings = true;
        } else if let Some(rest) = name.strip_prefix("skins/") {
            if is_plain_name(rest) {
                write_entry(&mut entry, &paths.root.join("skins").join(rest))?;
            }
        } else if let Some(rest) = name.strip_prefix("icons/") {
            if rest.split('/').all(is_plain_name) {
                write_entry(&mut entry, &paths.icons().join(rest))?;
            }
        } else if let Some(rest) = name.strip_prefix("instances/") {
            let mut parts = rest.splitn(2, '/');
            let id = parts.next().unwrap_or_default();
            let file_name = parts.next().unwrap_or_default();
            if file_name == "instance.json" && is_plain_name(id) {
                write_entry(
                    &mut entry,
                    &paths.instance_dir(id).join("instance.json"),
                )?;
            }
        }
    }

    if !restored_db && !restored_settings {
        return Err(AppError::new(
            "backup",
            "В архиве нет данных Lunex для восстановления",
        ));
    }
    Ok(())
}

/// Applies a staged restore before the database is opened. Runs on startup.
pub fn apply_pending_restore(paths: &Paths) {
    let restore = paths.root.join(DB_RESTORE);
    if restore.is_file() {
        let db = paths.db_file();
        let _ = std::fs::remove_file(db.with_extension("db-wal"));
        let _ = std::fs::remove_file(db.with_extension("db-shm"));
        let _ = std::fs::remove_file(&db);
        match std::fs::rename(&restore, &db) {
            Ok(()) => tracing::info!("Резервная копия базы данных восстановлена"),
            Err(error) => tracing::warn!("Не удалось восстановить базу данных: {error}"),
        }
    }
}

/// Applies a staged settings restore. Called from `Settings::load`.
pub fn take_pending_settings(path: &Path) -> Option<PathBuf> {
    let restore = path.with_file_name(SETTINGS_RESTORE);
    if restore.is_file() {
        Some(restore)
    } else {
        None
    }
}

fn add_file(
    zip: &mut zip::ZipWriter<std::fs::File>,
    source: &Path,
    name: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    let mut file = match std::fs::File::open(source) {
        Ok(file) => file,
        Err(_) => return Ok(()),
    };
    zip.start_file(name, options)?;
    let mut buffer = vec![0u8; 128 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        zip.write_all(&buffer[..read])?;
    }
    Ok(())
}

fn add_dir(
    zip: &mut zip::ZipWriter<std::fs::File>,
    root: &Path,
    prefix: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = entry.file_name().to_str().map(|name| name.to_string()) else {
            continue;
        };
        if path.is_dir() {
            add_dir(zip, &path, &format!("{prefix}/{name}"), options)?;
        } else if path.is_file() {
            add_file(zip, &path, &format!("{prefix}/{name}"), options)?;
        }
    }
    Ok(())
}

fn write_entry<R: Read>(entry: &mut R, target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::File::create(target)?;
    std::io::copy(entry, &mut file)?;
    Ok(())
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\\')
}
