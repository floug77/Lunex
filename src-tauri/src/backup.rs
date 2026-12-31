
use crate::error::{AppError, Result};
use crate::state::paths::Paths;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MANIFEST: &str = "manifest.json";
const DB_NAME: &str = "lunex.db";
const DB_RESTORE: &str = "lunex.db.restore";
const SETTINGS_RESTORE: &str = "settings.restore.json";




pub fn export_backup(paths: &Paths, destination: &Path) -> Result<u64> {
    let parent = destination
        .parent()
        .ok_or_else(|| AppError::new("backup", "Некорректный путь резервной копии"))?;
    std::fs::create_dir_all(parent)?;
    let base = destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("lunex-backup.zip");
    let temp = parent.join(format!(".{base}.{}.part", uuid::Uuid::new_v4()));
    let build = (|| -> Result<u64> {
        let file = std::fs::File::create(&temp)?;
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
        let _ = file.sync_all();
        Ok(file.metadata().map(|meta| meta.len()).unwrap_or(0))
    })();
    let bytes = match build {
        Ok(bytes) => bytes,
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            return Err(error);
        }
    };
    if let Err(error) = replace_file(&temp, destination) {
        let _ = std::fs::remove_file(&temp);
        return Err(AppError::io("Не удалось сохранить резервную копию", error));
    }
    Ok(bytes)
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
            .unwrap_or("restore"),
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
    let parent = target
        .parent()
        .ok_or_else(|| AppError::new("backup", "Некорректный путь восстановления"))?;
    std::fs::create_dir_all(parent)?;
    let base = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("restore.bin");
    let temp = parent.join(format!(".{base}.{}.part", uuid::Uuid::new_v4()));
    let write = (|| -> Result<()> {
        let mut file = std::fs::File::create(&temp)?;
        std::io::copy(entry, &mut file)?;
        let _ = file.sync_all();
        Ok(())
    })();
    if let Err(error) = write {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(error) = replace_file(&temp, target) {
        let _ = std::fs::remove_file(&temp);
        return Err(AppError::io(
            "Не удалось восстановить файл из резервной копии",
            error,
        ));
    }
    Ok(())
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\\')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths() -> Paths {
        let root = std::env::temp_dir().join(format!("lunex-backup-{}", uuid::Uuid::new_v4()));
        let paths = Paths::new(root);
        paths.ensure().unwrap();
        paths
    }

    #[test]
    fn export_backup_archives_data_and_replaces_existing_file() {
        let paths = temp_paths();
        std::fs::write(paths.db_file(), b"db-v1").unwrap();
        let instance_dir = paths.instance_dir("abc");
        std::fs::create_dir_all(&instance_dir).unwrap();
        std::fs::write(instance_dir.join("instance.json"), b"{\"id\":\"abc\"}").unwrap();
        std::fs::write(paths.icons().join("icon.png"), b"png").unwrap();
        let destination = paths.root.join("backup.zip");

        let first = export_backup(&paths, &destination).unwrap();
        assert!(first > 0);
        assert!(destination.is_file());
        std::fs::write(paths.db_file(), b"db-v2").unwrap();
        assert!(export_backup(&paths, &destination).unwrap() > 0);

        let file = std::fs::File::open(&destination).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let manifest: serde_json::Value = {
            let mut manifest = String::new();
            let mut entry = archive.by_name(MANIFEST).unwrap();
            std::io::Read::read_to_string(&mut entry, &mut manifest).unwrap();
            serde_json::from_str(&manifest).unwrap()
        };
        assert_eq!(manifest["app"], "lunex");
        let db = {
            let mut db = Vec::new();
            let mut entry = archive.by_name(DB_NAME).unwrap();
            std::io::Read::read_to_end(&mut entry, &mut db).unwrap();
            db
        };
        assert_eq!(db, b"db-v2");
        assert!(archive.by_name("icons/icon.png").is_ok());
        assert!(archive.by_name("instances/abc/instance.json").is_ok());

        let leftovers = std::fs::read_dir(&paths.root)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.ends_with(".part") || name.ends_with(".old"))
            .count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn import_backup_restores_data_and_skips_traversal() {
        let paths = temp_paths();
        let source = paths.root.join("source.zip");
        {
            let file = std::fs::File::create(&source).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file(MANIFEST, options).unwrap();
            std::io::Write::write_all(
                &mut zip,
                br#"{"format":1,"app":"lunex","version":"1.6.1"}"#,
            )
            .unwrap();
            zip.start_file(DB_NAME, options).unwrap();
            std::io::Write::write_all(&mut zip, b"db-restored").unwrap();
            zip.start_file("skins/avatar.png", options).unwrap();
            std::io::Write::write_all(&mut zip, b"skin").unwrap();
            zip.start_file("icons/icon.png", options).unwrap();
            std::io::Write::write_all(&mut zip, b"icon").unwrap();
            zip.start_file("instances/abc/instance.json", options).unwrap();
            std::io::Write::write_all(&mut zip, b"{\"id\":\"abc\"}").unwrap();
            zip.start_file("../escape.txt", options).unwrap();
            std::io::Write::write_all(&mut zip, b"escape").unwrap();
            zip.start_file("skins/../escape.png", options).unwrap();
            std::io::Write::write_all(&mut zip, b"escape").unwrap();
            zip.finish().unwrap();
        }

        import_backup(&paths, &source).unwrap();
        assert_eq!(
            std::fs::read(paths.root.join(DB_RESTORE)).unwrap(),
            b"db-restored"
        );
        assert_eq!(
            std::fs::read(paths.root.join("skins").join("avatar.png")).unwrap(),
            b"skin"
        );
        assert_eq!(
            std::fs::read(paths.icons().join("icon.png")).unwrap(),
            b"icon"
        );
        assert_eq!(
            std::fs::read(paths.instance_dir("abc").join("instance.json")).unwrap(),
            b"{\"id\":\"abc\"}"
        );
        assert!(!paths.root.parent().unwrap().join("escape.txt").exists());
        assert!(!paths.root.join("escape.png").exists());
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn import_backup_rejects_corrupt_archive() {
        let paths = temp_paths();
        let source = paths.root.join("broken.zip");
        std::fs::write(&source, b"broken").unwrap();
        assert!(import_backup(&paths, &source).is_err());
        assert!(!paths.root.join(DB_RESTORE).exists());
        let _ = std::fs::remove_dir_all(&paths.root);
    }
}
