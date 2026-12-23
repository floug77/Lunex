use crate::error::{AppError, Result};
use crate::instances::mods as mod_helpers;
use crate::instances::{backups_dir, mods_dir, Instance};
use crate::state::db::{self, InstalledContent};
use crate::state::paths::Paths;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MANIFEST_NAME: &str = "lunex-mod-backup.json";
const ARCHIVE_ROOT: &str = "mods";
const BACKUP_PREFIX: &str = "mods-";
const AUTO_BACKUP_KEEP: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModBackupManifest {
    format: u32,
    created_at: i64,
    reason: String,
    automatic: bool,
    mods: Vec<String>,
    #[serde(default)]
    content: Vec<InstalledContent>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModBackup {
    pub file_name: String,
    pub size: u64,
    pub created_at: i64,
    pub automatic: bool,
    pub reason: String,
    pub mod_count: usize,
}

fn mod_backups_dir(instance: &Instance, paths: &Paths) -> PathBuf {
    backups_dir(instance, paths).join("mods")
}

fn is_backup_file_name(name: &str) -> bool {
    name.starts_with(BACKUP_PREFIX)
        && name.ends_with(".zip")
        && !name.contains(['/', '\\'])
        && !name.starts_with('.')
}

fn record_matches_file(record_file_name: &str, mod_file_name: &str) -> bool {
    record_file_name == mod_file_name
        || format!("{record_file_name}.disabled") == mod_file_name
        || record_file_name.trim_end_matches(".disabled") == mod_file_name
}

fn snapshot_files(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if mod_helpers::is_mod_file_name(&name) {
            files.push(name);
        }
    }
    files.sort();
    files
}

fn read_manifest(archive: &mut zip::ZipArchive<std::fs::File>) -> Result<ModBackupManifest> {
    let mut entry = archive
        .by_name(MANIFEST_NAME)
        .map_err(|_| AppError::new("backup", "В архиве нет описания резервной копии"))?;
    if entry.size() > 1024 * 1024 {
        return Err(AppError::new("backup", "Описание резервной копии повреждено"));
    }
    let mut raw = String::new();
    entry.read_to_string(&mut raw)?;
    serde_json::from_str(&raw).map_err(|error| {
        AppError::new("backup", format!("Не удалось прочитать описание копии: {error}"))
    })
}

fn write_backup_archive(
    mods_root: &Path,
    backup_dir: &Path,
    files: &[String],
    content: Vec<InstalledContent>,
    reason: &str,
    automatic: bool,
) -> Result<ModBackup> {
    std::fs::create_dir_all(backup_dir)?;
    let created_at = chrono::Utc::now().timestamp();
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let unique: String = uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(8)
        .collect();
    let mode = if automatic { "auto" } else { "manual" };
    let file_name = format!("{BACKUP_PREFIX}{mode}-{stamp}-{unique}.zip");
    let target = backup_dir.join(&file_name);
    let manifest = ModBackupManifest {
        format: 1,
        created_at,
        reason: reason.to_string(),
        automatic,
        mods: files.to_vec(),
        content,
    };

    let write_result = (|| -> Result<()> {
        let file = std::fs::File::create(&target)?;
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(MANIFEST_NAME, options)?;
        zip.write_all(serde_json::to_string(&manifest)?.as_bytes())?;
        for name in files {
            zip.start_file(format!("{ARCHIVE_ROOT}/{name}"), options)?;
            let mut input = std::fs::File::open(mods_root.join(name))?;
            std::io::copy(&mut input, &mut zip)?;
        }
        zip.finish()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&target);
        return Err(error);
    }

    let size = std::fs::metadata(&target).map(|meta| meta.len()).unwrap_or(0);
    Ok(ModBackup {
        file_name,
        size,
        created_at,
        automatic,
        reason: reason.to_string(),
        mod_count: files.len(),
    })
}

fn prune_automatic_backups(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut auto_files: Vec<(SystemTime, String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_backup_file_name(&name) || !name.starts_with("mods-auto-") {
            continue;
        }
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        auto_files.push((modified, name, path));
    }
    auto_files.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    while auto_files.len() > keep.max(1) {
        let (_, _, path) = auto_files.remove(0);
        let _ = std::fs::remove_file(path);
    }
}

fn create_backup(
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    reason: &str,
    automatic: bool,
) -> Result<Option<ModBackup>> {
    let root = mods_dir(instance, paths);
    let files = snapshot_files(&root);
    if files.is_empty() {
        return Ok(None);
    }
    let recorded = {
        let connection = state.db.lock();
        db::list_content(&connection, &instance.id)?
    };
    let content = recorded
        .into_iter()
        .filter(|item| {
            files
                .iter()
                .any(|name| record_matches_file(&item.file_name, name))
        })
        .collect();
    let backup_dir = mod_backups_dir(instance, paths);
    let backup = write_backup_archive(
        &root,
        &backup_dir,
        &files,
        content,
        reason,
        automatic,
    )?;
    if automatic {
        prune_automatic_backups(&backup_dir, AUTO_BACKUP_KEEP);
    }
    Ok(Some(backup))
}

pub fn create_auto_backup(
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    reason: &str,
) -> Result<Option<ModBackup>> {
    create_backup(state, instance, paths, reason, true)
}

pub fn create_manual_backup(
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
) -> Result<ModBackup> {
    create_backup(state, instance, paths, "manual", false)?
        .ok_or_else(|| AppError::not_found("В сборке нет модов для резервной копии"))
}

pub fn list_backups(instance: &Instance, paths: &Paths) -> Result<Vec<ModBackup>> {
    let dir = mod_backups_dir(instance, paths);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(result);
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().to_string();
        if !is_backup_file_name(&file_name) || !entry.path().is_file() {
            continue;
        }
        let metadata = entry.metadata().ok();
        let modified = metadata
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);
        let size = metadata.map(|meta| meta.len()).unwrap_or(0);
        let parsed = std::fs::File::open(entry.path())
            .ok()
            .and_then(|file| zip::ZipArchive::new(file).ok())
            .and_then(|mut archive| read_manifest(&mut archive).ok());
        let fallback_automatic = file_name.starts_with("mods-auto-");
        let (created_at, reason, automatic, mod_count) = match parsed {
            Some(manifest) => (
                manifest.created_at,
                manifest.reason,
                manifest.automatic,
                manifest.mods.len(),
            ),
            None => (modified, "unknown".to_string(), fallback_automatic, 0),
        };
        result.push(ModBackup {
            file_name,
            size,
            created_at,
            automatic,
            reason,
            mod_count,
        });
    }
    result.sort_by(|left, right| {
        right
            .created_at
            .cmp(&left.created_at)
            .then_with(|| right.file_name.cmp(&left.file_name))
    });
    Ok(result)
}

pub fn delete_backup(instance: &Instance, paths: &Paths, file_name: &str) -> Result<()> {
    if !is_backup_file_name(file_name) {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    let path = mod_backups_dir(instance, paths).join(file_name);
    if !path.is_file() {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    std::fs::remove_file(&path)
        .map_err(|error| AppError::io("Не удалось удалить резервную копию", error))?;
    Ok(())
}

fn extract_backup_entries(
    backup: &Path,
    temp_dir: &Path,
) -> Result<(ModBackupManifest, Vec<String>)> {
    let file = std::fs::File::open(backup)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let manifest = read_manifest(&mut archive)?;
    std::fs::create_dir_all(temp_dir)?;
    let mut extracted = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let raw = entry.name().replace('\\', "/");
        let Some(name) = raw.strip_prefix(&format!("{ARCHIVE_ROOT}/")) else {
            continue;
        };
        if !mod_helpers::is_mod_file_name(name)
            || !manifest.mods.iter().any(|item| item == name)
        {
            continue;
        }
        let target = temp_dir.join(name);
        let mut output = std::fs::File::create(&target)?;
        std::io::copy(&mut entry, &mut output)?;
        if !extracted.iter().any(|item| item == name) {
            extracted.push(name.to_string());
        }
    }
    extracted.sort();
    Ok((manifest, extracted))
}

fn replace_snapshot_files(target_dir: &Path, temp_dir: &Path, files: &[String]) -> Result<()> {
    std::fs::create_dir_all(target_dir)?;
    for existing in snapshot_files(target_dir) {
        std::fs::remove_file(target_dir.join(existing))
            .map_err(|error| AppError::io("Не удалось очистить папку модов", error))?;
    }
    for name in files {
        std::fs::copy(temp_dir.join(name), target_dir.join(name))
            .map_err(|error| AppError::io("Не удалось восстановить файл мода", error))?;
    }
    Ok(())
}

pub fn restore_backup(
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    file_name: &str,
) -> Result<usize> {
    if !is_backup_file_name(file_name) {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    let backup = mod_backups_dir(instance, paths).join(file_name);
    if !backup.is_file() {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    let temp_dir = paths
        .temp()
        .join(format!("mod-restore-{}", uuid::Uuid::new_v4()));
    let result = (|| -> Result<usize> {
        let (manifest, files) = extract_backup_entries(&backup, &temp_dir)?;
        create_auto_backup(state, instance, paths, "before_restore")?;
        replace_snapshot_files(&mods_dir(instance, paths), &temp_dir, &files)?;
        let connection = state.db.lock();
        db::remove_instance_content(&connection, &instance.id)?;
        for mut item in manifest.content {
            item.instance_id = instance.id.clone();
            if files
                .iter()
                .any(|name| record_matches_file(&item.file_name, name))
            {
                db::record_content(&connection, &item)?;
            }
        }
        Ok(files.len())
    })();
    let _ = std::fs::remove_dir_all(&temp_dir);
    result
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVersionEntry {
    pub backup_file_name: String,
    pub mod_file_name: String,
    pub version_id: String,
    pub version_title: String,
    pub source: String,
    pub project_id: String,
    pub sha1: Option<String>,
    pub installed_at: i64,
    pub backup_created_at: i64,
    pub automatic: bool,
    pub reason: String,
}

pub fn list_mod_versions(
    instance: &Instance,
    paths: &Paths,
    project_id: Option<&str>,
    file_name: &str,
) -> Result<Vec<ModVersionEntry>> {
    let dir = mod_backups_dir(instance, paths);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let project = project_id.map(str::trim).filter(|value| !value.is_empty());
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(result);
    };
    for entry in entries.flatten() {
        let backup_file_name = entry.file_name().to_string_lossy().to_string();
        if !is_backup_file_name(&backup_file_name) || !entry.path().is_file() {
            continue;
        }
        let Ok(file) = std::fs::File::open(entry.path()) else {
            continue;
        };
        let Ok(mut archive) = zip::ZipArchive::new(file) else {
            continue;
        };
        let Ok(manifest) = read_manifest(&mut archive) else {
            continue;
        };
        for item in &manifest.content {
            let same_project = project
                .map(|value| item.project_id == value)
                .unwrap_or(false);
            let same_file = record_matches_file(&item.file_name, file_name)
                || item.file_name == file_name
                || item.file_name.trim_end_matches(".disabled")
                    == file_name.trim_end_matches(".disabled");
            if !same_project && !same_file {
                continue;
            }
            let Some(archived_name) = manifest
                .mods
                .iter()
                .find(|name| {
                    record_matches_file(&item.file_name, name)
                        || *name == &item.file_name
                        || name.trim_end_matches(".disabled")
                            == item.file_name.trim_end_matches(".disabled")
                })
                .cloned()
            else {
                continue;
            };
            result.push(ModVersionEntry {
                backup_file_name: backup_file_name.clone(),
                mod_file_name: archived_name,
                version_id: item.version_id.clone(),
                version_title: item.title.clone(),
                source: item.source.clone(),
                project_id: item.project_id.clone(),
                sha1: item.sha1.clone(),
                installed_at: item.installed_at,
                backup_created_at: manifest.created_at,
                automatic: manifest.automatic,
                reason: manifest.reason.clone(),
            });
        }
    }
    result.sort_by(|a, b| {
        b.backup_created_at
            .cmp(&a.backup_created_at)
            .then_with(|| a.mod_file_name.cmp(&b.mod_file_name))
    });
    Ok(result)
}

pub fn rollback_from_backup(
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    backup_file_name: &str,
    project_id: Option<&str>,
    file_name: &str,
) -> Result<String> {
    if !is_backup_file_name(backup_file_name) {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    let backup = mod_backups_dir(instance, paths).join(backup_file_name);
    if !backup.is_file() {
        return Err(AppError::not_found("Резервная копия не найдена"));
    }
    let file = std::fs::File::open(&backup)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let manifest = read_manifest(&mut archive)?;
    let project = project_id.map(str::trim).filter(|value| !value.is_empty());

    let chosen = manifest
        .content
        .iter()
        .filter(|item| {
            project
                .map(|value| item.project_id == value)
                .unwrap_or(false)
                || record_matches_file(&item.file_name, file_name)
                || item.file_name == file_name
                || item.file_name.trim_end_matches(".disabled")
                    == file_name.trim_end_matches(".disabled")
        })
        .find_map(|item| {
            let archived_name = manifest
                .mods
                .iter()
                .find(|name| {
                    record_matches_file(&item.file_name, name)
                        || *name == &item.file_name
                        || name.trim_end_matches(".disabled")
                            == item.file_name.trim_end_matches(".disabled")
                })
                .cloned()?;
            Some((item.clone(), archived_name))
        })
        .ok_or_else(|| AppError::not_found("В резервной копии нет выбранного мода"))?;
    let (record, archived_name) = chosen;

    let entry_name = format!("{ARCHIVE_ROOT}/{archived_name}");
    let mut bytes = Vec::new();
    let mut found = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let raw = entry.name().replace('\\', "/");
        if raw == entry_name {
            entry.read_to_end(&mut bytes)?;
            found = true;
            break;
        }
    }
    if !found {
        return Err(AppError::new(
            "backup",
            "В резервной копии отсутствует файл мода",
        ));
    }

    create_auto_backup(state, instance, paths, "before_rollback")?;
    let dir = mods_dir(instance, paths);
    std::fs::create_dir_all(&dir)?;
    let records = {
        let connection = state.db.lock();
        db::list_content(&connection, &instance.id)?
    };
    let targets: Vec<InstalledContent> = records
        .into_iter()
        .filter(|item| {
            project
                .map(|value| item.project_id == value)
                .unwrap_or(false)
                || record_matches_file(&item.file_name, file_name)
                || item.file_name == file_name
                || item.file_name.trim_end_matches(".disabled")
                    == file_name.trim_end_matches(".disabled")
        })
        .collect();
    let mut remove_names: Vec<String> = snapshot_files(&dir)
        .into_iter()
        .filter(|name| {
            targets
                .iter()
                .any(|item| record_matches_file(&item.file_name, name) || item.file_name == *name)
                || record_matches_file(file_name, name)
                || *name == file_name
                || name.trim_end_matches(".disabled") == file_name.trim_end_matches(".disabled")
        })
        .collect();
    if !remove_names.iter().any(|name| name == &archived_name) {
        remove_names.push(archived_name.clone());
    }
    for name in &remove_names {
        let path = dir.join(name);
        if path.is_file() {
            let _ = std::fs::remove_file(path);
        }
    }

    let dest = dir.join(&archived_name);
    std::fs::write(&dest, &bytes)?;
    let sha1 = crate::download::sha1_file(&dest)
        .ok()
        .or_else(|| record.sha1.clone());
    {
        let connection = state.db.lock();
        for item in &targets {
            db::remove_content(&connection, &instance.id, &item.file_name)?;
        }
        for name in &remove_names {
            if *name != archived_name {
                let _ = db::remove_content(&connection, &instance.id, name);
            }
        }
        db::record_content(
            &connection,
            &InstalledContent {
                instance_id: instance.id.clone(),
                source: record.source,
                project_id: record.project_id,
                version_id: record.version_id,
                kind: "mod".into(),
                file_name: archived_name.clone(),
                sha1,
                download_url: record.download_url,
                title: record.title,
                installed_at: chrono::Utc::now().timestamp(),
            },
        )?;
    }
    Ok(archived_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::DownloadManager;
    use crate::instances::{InstanceSettings, LoaderInfo};
    use crate::minecraft::launch::GameManager;
    use crate::state::settings::Settings;
    use parking_lot::{Mutex, RwLock};

    fn instance(id: &str) -> Instance {
        Instance {
            id: id.to_string(),
            name: id.to_string(),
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
        }
    }

    fn temp_state() -> (AppState, Paths, Instance) {
        let root = std::env::temp_dir().join(format!(
            "lunex-mod-backups-{}",
            uuid::Uuid::new_v4()
        ));
        let paths = Paths::new(root);
        paths.ensure().unwrap();
        let connection = db::open(&paths.db_file()).unwrap();
        let state = AppState {
            http: RwLock::new(reqwest::Client::new()),
            db: Mutex::new(connection),
            settings: RwLock::new(Settings::default()),
            paths: RwLock::new(paths.clone()),
            downloads: DownloadManager::new(),
            game: GameManager::default(),
        };
        let instance = instance("test");
        std::fs::create_dir_all(mods_dir(&instance, &paths)).unwrap();
        (state, paths, instance)
    }

    fn write_mod(paths: &Paths, instance: &Instance, name: &str, content: &[u8]) {
        let dir = mods_dir(instance, paths);
        std::fs::create_dir_all(&dir).unwrap();
        let mut file = std::fs::File::create(dir.join(name)).unwrap();
        file.write_all(content).unwrap();
    }

    #[test]
    fn creates_lists_and_restores_snapshot_with_content_metadata() {
        let (state, paths, instance) = temp_state();
        write_mod(&paths, &instance, "sodium.jar", b"sodium-v1");
        write_mod(&paths, &instance, "lithium.jar.disabled", b"lithium-v1");
        {
            let connection = state.db.lock();
            db::record_content(
                &connection,
                &InstalledContent {
                    instance_id: instance.id.clone(),
                    source: "modrinth".into(),
                    project_id: "sodium-project".into(),
                    version_id: "sodium-v1-id".into(),
                    kind: "mod".into(),
                    file_name: "sodium.jar".into(),
                    sha1: Some(crate::download::sha1_bytes(b"sodium-v1")),
                    download_url: Some("https://example.invalid/sodium.jar".into()),
                    title: "Sodium 1".into(),
                    installed_at: 1,
                },
            )
            .unwrap();
            db::record_content(
                &connection,
                &InstalledContent {
                    instance_id: instance.id.clone(),
                    source: "modrinth".into(),
                    project_id: "lithium-project".into(),
                    version_id: "lithium-v1-id".into(),
                    kind: "mod".into(),
                    file_name: "lithium.jar".into(),
                    sha1: Some(crate::download::sha1_bytes(b"lithium-v1")),
                    download_url: None,
                    title: "Lithium 1".into(),
                    installed_at: 1,
                },
            )
            .unwrap();
        }

        let backup = create_manual_backup(&state, &instance, &paths).unwrap();
        assert_eq!(backup.mod_count, 2);
        assert!(!backup.automatic);
        let listed = list_backups(&instance, &paths).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].reason, "manual");
        assert_eq!(listed[0].mod_count, 2);

        write_mod(&paths, &instance, "sodium.jar", b"sodium-v2");
        std::fs::remove_file(mods_dir(&instance, &paths).join("lithium.jar.disabled")).unwrap();
        let restored = restore_backup(&state, &instance, &paths, &backup.file_name).unwrap();
        assert_eq!(restored, 2);
        let dir = mods_dir(&instance, &paths);
        assert_eq!(std::fs::read(dir.join("sodium.jar")).unwrap(), b"sodium-v1");
        assert_eq!(
            std::fs::read(dir.join("lithium.jar.disabled")).unwrap(),
            b"lithium-v1"
        );

        let content = {
            let connection = state.db.lock();
            db::list_content(&connection, &instance.id).unwrap()
        };
        assert_eq!(content.len(), 2);
        assert!(content.iter().any(|item| item.version_id == "sodium-v1-id"));
        assert!(content.iter().any(|item| item.version_id == "lithium-v1-id"));

        let backups = list_backups(&instance, &paths).unwrap();
        assert_eq!(backups.len(), 2);
        assert!(backups.iter().any(|item| item.reason == "before_restore"));

        delete_backup(&instance, &paths, &backup.file_name).unwrap();
        assert_eq!(list_backups(&instance, &paths).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn rejects_path_traversal_and_skips_empty_snapshots() {
        let (state, paths, instance) = temp_state();
        assert!(create_auto_backup(&state, &instance, &paths, "before_delete")
            .unwrap()
            .is_none());
        assert!(create_manual_backup(&state, &instance, &paths).is_err());
        assert!(delete_backup(&instance, &paths, "../mods-auto.zip").is_err());
        assert!(restore_backup(&state, &instance, &paths, "../mods-auto.zip").is_err());
        assert!(list_backups(&instance, &paths).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn prunes_old_automatic_backups_but_keeps_manual_ones() {
        let (state, paths, instance) = temp_state();
        write_mod(&paths, &instance, "mod.jar", b"mod");
        let manual = create_manual_backup(&state, &instance, &paths).unwrap();
        for _ in 0..(AUTO_BACKUP_KEEP + 3) {
            create_auto_backup(&state, &instance, &paths, "before_update").unwrap();
        }
        let listed = list_backups(&instance, &paths).unwrap();
        assert_eq!(
            listed.iter().filter(|item| item.automatic).count(),
            AUTO_BACKUP_KEEP
        );
        assert!(listed.iter().any(|item| item.file_name == manual.file_name));
        let _ = std::fs::remove_dir_all(&paths.root);
    }
}
