
use crate::content::mod_backups::ModVersionEntry;
use crate::content::updates::{self, ModUpdate, ModUpdatePref, ModUpdateState};
use crate::error::{AppError, Result};
use crate::instances::misc;
use crate::instances::mods::{self, ModEntry, PackEntry};
use crate::instances::servers::{self, ServerEntry};
use crate::instances::worlds::{self, WorldDetails, WorldEdit, WorldEntry};
use crate::instances::{
    self, save_instance, Instance, InstanceSettings, LoaderInfo,
};
use crate::loaders::install_loader;
use crate::state::paths::Paths;
use crate::state::AppState;
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, State};

fn ensure_not_running(state: &AppState, instance_id: &str) -> Result<()> {
    if state.game.is_running() && state.game.current_instance().as_deref() == Some(instance_id) {
        return Err(AppError::new(
            "game_running",
            "Остановите игру, чтобы изменить настройки или файлы этого мира",
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn list_instances(state: State<'_, AppState>) -> Result<Vec<Instance>> {
    instances::list_instances(&state.paths())
}

#[tauri::command]
pub fn get_instance(state: State<'_, AppState>, instance_id: String) -> Result<Instance> {
    instances::load_instance(&state.paths(), &instance_id)
}

#[tauri::command]
pub async fn create_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    game_version: String,
    loader_kind: String,
    loader_version: String,
    group: Option<String>,
    icon_path: Option<String>,
    memory_max_mb: Option<u32>,
) -> Result<Instance> {
    let name = name.trim().to_string();
    if name.is_empty() || name.len() > 64 {
        return Err(AppError::new(
            "instance_name",
            "Название сборки должно быть от 1 до 64 символов",
        ));
    }
    if game_version.trim().is_empty() {
        return Err(AppError::new("version", "Выберите версию Minecraft"));
    }
    let settings = state.settings();
    let paths = state.paths();
    let kind = if loader_kind.trim().is_empty() {
        "vanilla".to_string()
    } else {
        loader_kind
    };
    let loader_version = crate::loaders::resolve_loader_version(
        &state.client(),
        &kind,
        &game_version,
        &loader_version,
    )
    .await?;
    let loader = LoaderInfo {
        kind: kind.clone(),
        version: loader_version,
    };

    let now = chrono::Utc::now().timestamp();
    let mut instance = Instance {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        icon: None,
        game_version: game_version.clone(),
        version_id: game_version,
        loader,
        group: group.filter(|value| !value.trim().is_empty()),
        created_at: now,
        last_played: None,
        play_time_secs: 0,
        settings: InstanceSettings::from_global(&settings),
    };
    if let Some(memory) = memory_max_mb {
        instance.settings.memory_max_mb = memory.max(512);
    }
    instances::ensure_layout(&paths, &instance.id)?;
    let game_dir = instance.game_dir(&paths);

    let result = install_loader(
        &app,
        &state,
        &paths,
        &settings,
        &instance.loader.kind,
        &instance.game_version,
        &instance.loader.version,
        &game_dir,
    )
    .await;

    let version_id = match result {
        Ok(version_id) => version_id,
        Err(error) => {
            let _ = std::fs::remove_dir_all(paths.instance_dir(&instance.id));
            return Err(error);
        }
    };
    instance.version_id = version_id;

    if let Some(icon) = icon_path {
        if let Ok(relative) = copy_instance_icon(&paths, &instance.id, Path::new(&icon)) {
            instance.icon = Some(relative);
        }
    }
    save_instance(&paths, &instance)?;
    let _ = app.emit("instances:changed", ());
    Ok(instance)
}

fn copy_instance_icon(paths: &Paths, id: &str, source: &Path) -> Result<String> {
    let extension = source
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !["png", "jpg", "jpeg", "webp"].contains(&extension.as_str()) {
        return Err(AppError::new(
            "icon_format",
            "Иконка должна быть PNG, JPG или WebP",
        ));
    }
    let metadata = std::fs::metadata(source)
        .map_err(|e| AppError::io("Не удалось прочитать иконку", e))?;
    if metadata.len() > 8 * 1024 * 1024 {
        return Err(AppError::new("icon_size", "Иконка больше 8 МБ"));
    }
    let dir = paths.instance_dir(id);
    std::fs::create_dir_all(&dir)?;
    let file_name = format!("icon.{extension}");
    std::fs::copy(source, dir.join(&file_name))
        .map_err(|e| AppError::io("Не удалось скопировать иконку", e))?;
    Ok(file_name)
}

#[tauri::command]
pub fn update_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance: Instance,
) -> Result<Instance> {
    let paths = state.paths();
    let mut existing = instances::load_instance(&paths, &instance.id)?;
    existing.name = instance.name.trim().to_string();
    existing.group = instance.group.filter(|value| !value.trim().is_empty());
    existing.settings = instance.settings;
    if existing.settings.memory_min_mb > existing.settings.memory_max_mb {
        existing.settings.memory_min_mb = existing.settings.memory_max_mb;
    }
    save_instance(&paths, &existing)?;
    let _ = app.emit("instances:changed", ());
    Ok(existing)
}

#[tauri::command]
pub fn delete_instance(app: AppHandle, state: State<'_, AppState>, instance_id: String) -> Result<()> {
    let paths = state.paths();
    instances::delete_instance(&paths, &instance_id)?;
    {
        let connection = state.db.lock();
        crate::state::db::remove_instance_content(&connection, &instance_id)?;
    }
    let mut settings = state.settings();
    if settings.last_instance.as_deref() == Some(instance_id.as_str()) {
        settings.last_instance = None;
        state.apply_settings(settings)?;
    }
    let _ = app.emit("instances:changed", ());
    Ok(())
}

#[tauri::command]
pub fn copy_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    new_name: String,
) -> Result<Instance> {
    let instance = instances::copy_instance(&state.paths(), &instance_id, &new_name)?;
    let _ = app.emit("instances:changed", ());
    Ok(instance)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceUsage {
    pub instance_id: String,
    pub bytes: u64,
}

#[tauri::command]
pub async fn instances_disk_usage(
    state: State<'_, AppState>,
) -> Result<Vec<InstanceUsage>> {
    let paths = state.paths();
    tokio::task::spawn_blocking(move || {
        let list = instances::list_instances(&paths)?;
        Ok::<Vec<InstanceUsage>, AppError>(
            list.into_iter()
                .map(|instance| InstanceUsage {
                    bytes: instances::dir_size(&instance.dir(&paths)),
                    instance_id: instance.id,
                })
                .collect(),
        )
    })
    .await?
}

#[tauri::command]
pub fn rename_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    new_name: String,
) -> Result<Instance> {    let name = new_name.trim();
    if name.is_empty() {
        return Err(AppError::new("instance_name", "Название не может быть пустым"));
    }
    let paths = state.paths();
    let mut instance = instances::load_instance(&paths, &instance_id)?;
    instance.name = name.to_string();
    save_instance(&paths, &instance)?;
    let _ = app.emit("instances:changed", ());
    Ok(instance)
}

#[tauri::command]
pub fn open_instance_folder(state: State<'_, AppState>, instance_id: String) -> Result<()> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    crate::state::paths::open_folder(&instance.game_dir(&paths))
}

#[tauri::command]
pub fn set_instance_icon(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    source_path: String,
) -> Result<Instance> {
    let paths = state.paths();
    let mut instance = instances::load_instance(&paths, &instance_id)?;
    let source = PathBuf::from(source_path);
    let extension = source
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !["png", "jpg", "jpeg", "webp"].contains(&extension.as_str()) {
        return Err(AppError::new(
            "icon_format",
            "Иконка должна быть PNG, JPG или WebP",
        ));
    }
    let metadata = std::fs::metadata(&source)
        .map_err(|e| AppError::io("Не удалось прочитать иконку", e))?;
    if metadata.len() > 8 * 1024 * 1024 {
        return Err(AppError::new("icon_size", "Иконка больше 8 МБ"));
    }
    let dest = paths
        .instance_dir(&instance.id)
        .join(format!("icon.{extension}"));
    std::fs::copy(&source, &dest)?;
    for old in ["png", "jpg", "jpeg", "webp"] {
        let candidate = paths
            .instance_dir(&instance.id)
            .join(format!("icon.{old}"));
        if candidate != dest && candidate.is_file() {
            let _ = std::fs::remove_file(candidate);
        }
    }
    instance.icon = Some(format!("icon.{extension}"));
    save_instance(&paths, &instance)?;
    let _ = app.emit("instances:changed", ());
    Ok(instance)
}

#[tauri::command]
pub async fn set_instance_loader(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    loader_kind: String,
    loader_version: String,
    game_version: Option<String>,
) -> Result<Instance> {
    let paths = state.paths();
    let settings = state.settings();
    let mut instance = instances::load_instance(&paths, &instance_id)?;
    let new_game_version = game_version
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| instance.game_version.clone());
    let kind = if loader_kind.trim().is_empty() {
        "vanilla".to_string()
    } else {
        loader_kind
    };
    let loader_version = crate::loaders::resolve_loader_version(
        &state.client(),
        &kind,
        &new_game_version,
        &loader_version,
    )
    .await?;
    let game_dir = instance.game_dir(&paths);
    let version_id = install_loader(
        &app,
        &state,
        &paths,
        &settings,
        &kind,
        &new_game_version,
        &loader_version,
        &game_dir,
    )
    .await?;
    instance.game_version = new_game_version;
    instance.loader = LoaderInfo {
        kind,
        version: loader_version,
    };
    instance.version_id = version_id;
    save_instance(&paths, &instance)?;
    let _ = app.emit("instances:changed", ());
    Ok(instance)
}


#[tauri::command]
pub fn list_groups(state: State<'_, AppState>) -> Result<Vec<String>> {
    Ok(instances::list_groups(&state.paths()))
}

#[tauri::command]
pub fn add_group(state: State<'_, AppState>, name: String) -> Result<Vec<String>> {
    instances::add_group(&state.paths(), &name)
}

#[tauri::command]
pub fn remove_group(state: State<'_, AppState>, name: String) -> Result<Vec<String>> {
    instances::remove_group(&state.paths(), &name)
}

#[tauri::command]
pub fn rename_group(
    state: State<'_, AppState>,
    old_name: String,
    new_name: String,
) -> Result<Vec<String>> {
    instances::rename_group(&state.paths(), &old_name, &new_name)
}


#[tauri::command]
pub fn list_mods(state: State<'_, AppState>, instance_id: String) -> Result<Vec<ModEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let mut entries = mods::list_mods(&instance, &paths)?;
    let recorded = {
        let connection = state.db.lock();
        crate::state::db::list_content(&connection, &instance_id)?
    };
    for entry in &mut entries {
        if let Some(item) = recorded.iter().find(|item| {
            item.file_name == entry.file_name
                || entry.sha1.as_deref() == item.sha1.as_deref()
        }) {
            entry.source = Some(item.source.clone());
            entry.project_id = Some(item.project_id.clone());
            entry.installed_version_id = Some(item.version_id.clone());
        }
    }
    Ok(entries)
}

#[tauri::command]
pub fn toggle_mod(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
    enabled: bool,
) -> Result<String> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    mods::toggle_mod(&instance, &paths, &file_name, enabled)
}

#[tauri::command]
pub fn delete_mod(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> Result<()> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    crate::content::mod_backups::create_auto_backup(&state, &instance, &paths, "before_delete")?;
    mods::delete_mod(&instance, &paths, &file_name)?;
    let connection = state.db.lock();
    crate::state::db::remove_content(&connection, &instance_id, &file_name)?;
    let _ = app.emit("mods:changed", &instance_id);
    Ok(())
}

#[tauri::command]
pub fn add_mods(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    files: Vec<String>,
) -> Result<Vec<String>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let added = mods::add_mod_files(&instance, &paths, &files)?;
    let _ = app.emit("mods:changed", &instance_id);
    Ok(added)
}

#[tauri::command]
pub async fn migrate_mods(
    app: AppHandle,
    state: State<'_, AppState>,
    source_instance_id: String,
    target_instance_id: String,
    file_names: Vec<String>,
    overwrite: bool,
    delete_source: bool,
    install_dependencies: bool,
) -> Result<crate::content::migration::ModMigrationResult> {
    let paths = state.paths();
    let source = instances::load_instance(&paths, &source_instance_id)?;
    let target = instances::load_instance(&paths, &target_instance_id)?;
    let result = crate::content::migration::migrate_mods(
        &app,
        &state,
        &source,
        &target,
        &paths,
        &file_names,
        overwrite,
        delete_source,
        install_dependencies,
    )
    .await?;
    let _ = app.emit("mods:changed", &target_instance_id);
    if delete_source {
        let _ = app.emit("mods:changed", &source_instance_id);
    }
    Ok(result)
}

#[tauri::command]
pub fn list_mod_backups(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Vec<crate::content::mod_backups::ModBackup>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    crate::content::mod_backups::list_backups(&instance, &paths)
}

#[tauri::command]
pub fn create_mod_backup(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<crate::content::mod_backups::ModBackup> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    crate::content::mod_backups::create_manual_backup(&state, &instance, &paths)
}

#[tauri::command]
pub fn restore_mod_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> Result<usize> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let restored = crate::content::mod_backups::restore_backup(
        &state,
        &instance,
        &paths,
        &file_name,
    )?;
    let _ = app.emit("mods:changed", &instance_id);
    Ok(restored)
}

#[tauri::command]
pub fn delete_mod_backup(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> Result<()> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    crate::content::mod_backups::delete_backup(&instance, &paths, &file_name)
}

#[tauri::command]
pub async fn check_mod_updates(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<updates::UpdateCheckResult> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let result = updates::check_updates(&state, &instance, &paths).await?;
    let _ = updates::record_history(&state, &instance_id, result.updates.len(), 0, "check");
    Ok(result)
}

#[tauri::command]
pub fn get_mod_update_state(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<ModUpdateState> {
    let paths = state.paths();
    let _ = instances::load_instance(&paths, &instance_id)?;
    Ok(updates::get_update_state(&state, &instance_id))
}

#[tauri::command]
pub fn set_mod_update_pref(
    state: State<'_, AppState>,
    instance_id: String,
    pref: ModUpdatePref,
) -> Result<ModUpdateState> {
    let paths = state.paths();
    let _ = instances::load_instance(&paths, &instance_id)?;
    updates::set_update_pref(&state, &instance_id, pref)?;
    Ok(updates::get_update_state(&state, &instance_id))
}

#[tauri::command]
pub fn list_mod_versions(
    state: State<'_, AppState>,
    instance_id: String,
    project_id: Option<String>,
    file_name: String,
) -> Result<Vec<ModVersionEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    crate::content::mod_backups::list_mod_versions(
        &instance,
        &paths,
        project_id.as_deref(),
        &file_name,
    )
}

#[tauri::command]
pub fn rollback_mod_version(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    backup_file_name: String,
    project_id: Option<String>,
    file_name: String,
) -> Result<String> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let restored = crate::content::mod_backups::rollback_from_backup(
        &state,
        &instance,
        &paths,
        &backup_file_name,
        project_id.as_deref(),
        &file_name,
    )?;
    let _ = app.emit("mods:changed", &instance_id);
    Ok(restored)
}

#[tauri::command]
pub async fn update_mod(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    update: ModUpdate,
) -> Result<()> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    updates::apply_update(&app, &state, &instance, &paths, &update).await?;
    let _ = app.emit("mods:changed", &instance_id);
    Ok(())
}

#[tauri::command]
pub async fn update_all_mods(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Vec<String>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let result = updates::check_updates(&state, &instance, &paths).await?;
    let mut errors = Vec::new();
    let mut updated = 0;
    for update in result.updates.iter().filter(|update| !update.manual) {
        match updates::apply_update(&app, &state, &instance, &paths, update).await {
            Ok(()) => updated += 1,
            Err(error) => errors.push(format!("{}: {}", update.title, error.log_line())),
        }
    }
    let _ = updates::record_history(
        &state,
        &instance_id,
        result.updates.iter().filter(|update| !update.manual).count(),
        updated,
        "update_all",
    );
    let _ = app.emit("mods:changed", &instance_id);
    if errors.is_empty() {
        Ok(vec![format!("Обновлено модов: {updated}")])
    } else {
        Ok(errors)
    }
}


#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalUpdateReport {
    pub updated: usize,
    pub instances: usize,
    pub errors: Vec<String>,
}

#[tauri::command]
pub async fn update_all_mods_everywhere(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<GlobalUpdateReport> {
    let paths = state.paths();
    let list = instances::list_instances(&paths)?;
    let total_instances = list.len();
    let mut updated = 0usize;
    let mut errors = Vec::new();
    let mut touched = 0usize;
    for instance in list {
        let result = match updates::check_updates(&state, &instance, &paths).await {
            Ok(result) => result,
            Err(error) => {
                errors.push(format!("{}: {}", instance.name, error.log_line()));
                continue;
            }
        };
        let pending: Vec<_> = result
            .updates
            .iter()
            .filter(|update| !update.manual)
            .cloned()
            .collect();
        if pending.is_empty() {
            continue;
        }
        touched += 1;
        for update in pending {
            match updates::apply_update(&app, &state, &instance, &paths, &update).await {
                Ok(()) => {
                    updated += 1;
                    let _ = app.emit("mods:changed", &instance.id);
                }
                Err(error) => errors.push(format!(
                    "{} · {}: {}",
                    instance.name, update.title, error.log_line()
                )),
            }
        }
    }
    Ok(GlobalUpdateReport {
        updated,
        instances: total_instances.min(touched),
        errors,
    })
}

#[tauri::command]
pub fn list_packs(
    state: State<'_, AppState>,
    instance_id: String,
    kind: String,
) -> Result<Vec<PackEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    mods::list_packs(&instance, &paths, &kind)
}

#[tauri::command]
pub fn toggle_pack(
    state: State<'_, AppState>,
    instance_id: String,
    kind: String,
    file_name: String,
    enabled: bool,
) -> Result<String> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    mods::toggle_pack(&instance, &paths, &kind, &file_name, enabled)
}

#[tauri::command]
pub fn delete_pack(
    state: State<'_, AppState>,
    instance_id: String,
    kind: String,
    file_name: String,
) -> Result<()> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    mods::delete_pack(&instance, &paths, &kind, &file_name)?;
    let connection = state.db.lock();
    crate::state::db::remove_content(&connection, &instance_id, &file_name)?;
    Ok(())
}

#[tauri::command]
pub fn add_packs(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    kind: String,
    files: Vec<String>,
) -> Result<Vec<String>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let dir = instances::content_dir(&instance, &paths, &kind);
    std::fs::create_dir_all(&dir)?;
    let mut added = Vec::new();
    for file in files {
        let source = PathBuf::from(&file);
        if !source.is_file() {
            continue;
        }
        let name = source
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let dest = dir.join(&name);
        std::fs::copy(&source, &dest)?;
        added.push(name);
    }
    let _ = app.emit("mods:changed", &instance_id);
    Ok(added)
}


#[tauri::command]
pub fn list_worlds(state: State<'_, AppState>, instance_id: String) -> Result<Vec<WorldEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    worlds::list_worlds(&instance, &paths)
}

#[tauri::command]
pub async fn backup_world(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
) -> Result<String> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || worlds::backup_world(&instance, &paths, &folder))
        .await?
}

#[tauri::command]
pub async fn delete_world(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
) -> Result<()> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || worlds::delete_world(&instance, &paths, &folder))
        .await?
}

#[tauri::command]
pub fn get_world_details(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
) -> Result<WorldDetails> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    worlds::get_world_details(&instance, &paths, &folder)
}

#[tauri::command]
pub async fn update_world(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
    edit: WorldEdit,
) -> Result<WorldEntry> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || {
        worlds::update_world(&instance, &paths, &folder, &edit)
    })
    .await?
}

#[tauri::command]
pub async fn duplicate_world(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
) -> Result<WorldEntry> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || worlds::duplicate_world(&instance, &paths, &folder))
        .await?
}

#[tauri::command]
pub async fn rename_world_folder(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
    new_folder: String,
) -> Result<WorldEntry> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || {
        worlds::rename_world_folder(&instance, &paths, &folder, &new_folder)
    })
    .await?
}

#[tauri::command]
pub async fn export_world(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
    destination: String,
) -> Result<String> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || {
        worlds::export_world(&instance, &paths, &folder, &destination)
    })
    .await?
}

#[tauri::command]
pub async fn import_world(
    state: State<'_, AppState>,
    instance_id: String,
    source_path: String,
) -> Result<WorldEntry> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || {
        worlds::import_world(&instance, &paths, &source_path)
    })
    .await?
}

#[tauri::command]
pub async fn set_world_icon(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
    source_path: String,
) -> Result<WorldEntry> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || {
        worlds::set_world_icon(&instance, &paths, &folder, &source_path)
    })
    .await?
}

#[tauri::command]
pub fn get_game_options(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<crate::minecraft::options::GameOptions> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    crate::minecraft::options::read_options(&instance.game_dir(&paths))
}

#[tauri::command]
pub fn save_game_options(
    state: State<'_, AppState>,
    instance_id: String,
    options: crate::minecraft::options::GameOptions,
) -> Result<crate::minecraft::options::GameOptions> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let backup_dir = instances::backups_dir(&instance, &paths);
    crate::minecraft::options::save_options(
        &instance.game_dir(&paths),
        &backup_dir,
        &options,
    )
}

#[tauri::command]
pub fn apply_game_options_preset(
    state: State<'_, AppState>,
    instance_id: String,
    preset: String,
) -> Result<crate::minecraft::options::GameOptions> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let game_dir = instance.game_dir(&paths);
    let mut options = crate::minecraft::options::read_options(&game_dir)?;
    crate::minecraft::options::apply_preset(&mut options, &preset)?;
    let backup_dir = instances::backups_dir(&instance, &paths);
    crate::minecraft::options::save_options(&game_dir, &backup_dir, &options)
}

#[tauri::command]
pub fn reset_game_options(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<crate::minecraft::options::GameOptions> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let game_dir = instance.game_dir(&paths);
    let backup_dir = instances::backups_dir(&instance, &paths);
    crate::minecraft::options::save_options(
        &game_dir,
        &backup_dir,
        &crate::minecraft::options::GameOptions::default(),
    )
}

#[tauri::command]
pub fn list_world_backups(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Vec<worlds::WorldBackup>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    worlds::list_backups(&instance, &paths)
}

#[tauri::command]
pub async fn restore_world_backup(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> Result<usize> {
    ensure_not_running(&state, &instance_id)?;
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || worlds::restore_backup(&instance, &paths, &file_name))
        .await?
}

#[tauri::command]
pub async fn delete_world_backup(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> Result<()> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    tokio::task::spawn_blocking(move || worlds::delete_backup(&instance, &paths, &file_name))
        .await?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModIssue {
    pub title: String,
    pub file_name: String,
    pub reason: String,
    pub detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModAnalysis {
    pub enabled: usize,
    pub conflicts: Vec<ModIssue>,
    pub duplicates: Vec<String>,
    pub missing: Vec<ModIssue>,
}

#[tauri::command]
pub fn analyze_mods(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<ModAnalysis> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let entries = mods::list_mods(&instance, &paths)?;
    let enabled: Vec<_> = entries.iter().filter(|entry| entry.enabled).collect();
    let loader = instance.loader.kind.to_lowercase();

    let mut conflicts = Vec::new();
    let mut groups: std::collections::HashMap<String, Vec<&ModEntry>> =
        std::collections::HashMap::new();
    for entry in &enabled {
        let key = entry
            .mod_id
            .clone()
            .unwrap_or_else(|| entry.title.clone())
            .trim()
            .to_lowercase();
        if !key.is_empty() {
            groups.entry(key).or_default().push(entry);
        }
        if !entry.loaders.is_empty() && loader != "vanilla" {
            let compatible = entry.loaders.iter().any(|item| {
                let item = item.to_lowercase();
                item == loader || (loader == "quilt" && item == "fabric")
            });
            if !compatible {
                conflicts.push(ModIssue {
                    title: entry.title.clone(),
                    file_name: entry.file_name.clone(),
                    reason: "loader".into(),
                    detail: entry.loaders.join(", "),
                });
                continue;
            }
        }
        if let Some(requirement) = entry.minecraft_requirement.as_deref() {
            if !mods::requirement_allows(requirement, &instance.game_version) {
                conflicts.push(ModIssue {
                    title: entry.title.clone(),
                    file_name: entry.file_name.clone(),
                    reason: "version".into(),
                    detail: requirement.to_string(),
                });
            }
        }
    }
    let duplicates = groups
        .values()
        .filter(|list| list.len() > 1)
        .map(|list| list[0].title.clone())
        .collect::<Vec<_>>();

    let known: std::collections::HashSet<String> = enabled
        .iter()
        .filter_map(|entry| entry.mod_id.clone())
        .map(|id| id.to_lowercase())
        .collect();
    let has_fabric_api = known.contains("fabric-api");
    let mut missing = Vec::new();
    for entry in &enabled {
        for dependency in &entry.dependencies {
            let id = dependency.to_lowercase();
            let bundled = matches!(
                id.as_str(),
                "mixinextras" | "mixinextras-fabric" | "fabric-loader" | "fabricloader"
            );
            if known.contains(&id)
                || bundled
                || (has_fabric_api && id.starts_with("fabric-"))
            {
                continue;
            }
            missing.push(ModIssue {
                title: entry.title.clone(),
                file_name: entry.file_name.clone(),
                reason: "dependency".into(),
                detail: dependency.clone(),
            });
        }
    }

    Ok(ModAnalysis {
        enabled: enabled.len(),
        conflicts,
        duplicates,
        missing,
    })
}

#[tauri::command]
pub fn recommend_memory(
    state: State<'_, AppState>,
    instance_id: Option<String>,
) -> Result<u64> {
    use sysinfo::System;
    let mut system = System::new();
    system.refresh_memory();
    let total_mb = system.total_memory() / 1024 / 1024;
    let mut estimate = 2048u64;
    if let Some(instance_id) = instance_id {
        let paths = state.paths();
        let instance = instances::load_instance(&paths, &instance_id)?;
        let entries = mods::list_mods(&instance, &paths).unwrap_or_default();
        let enabled = entries.iter().filter(|entry| entry.enabled).count() as u64;
        estimate += enabled * 96;
        if let Some(minor) = instance
            .game_version
            .split('.')
            .nth(1)
            .and_then(|value| value.parse::<u64>().ok())
        {
            if minor >= 18 {
                estimate += 512;
            }
            if minor >= 20 {
                estimate += 256;
            }
        }
    }
    let ceiling = ((total_mb as f64) * 0.6) as u64;
    let ceiling = (ceiling / 512).max(4) * 512;
    let floor = 2048u64.min(ceiling);
    let rounded = ((estimate / 512).max(floor / 512)) * 512;
    Ok(rounded.clamp(floor, ceiling.min(32768)))
}


#[tauri::command]
pub fn list_servers(state: State<'_, AppState>, instance_id: String) -> Result<Vec<ServerEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    servers::list_servers(&instance, &paths)
}

#[tauri::command]
pub fn save_servers(
    state: State<'_, AppState>,
    instance_id: String,
    servers: Vec<ServerEntry>,
) -> Result<Vec<ServerEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    servers::save_servers(&instance, &paths, &servers)?;
    servers::list_servers(&instance, &paths)
}

#[tauri::command]
pub fn upsert_server(
    state: State<'_, AppState>,
    instance_id: String,
    server: ServerEntry,
    index: Option<usize>,
) -> Result<Vec<ServerEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    servers::upsert_server(&instance, &paths, &server, index)
}

#[tauri::command]
pub fn delete_server(
    state: State<'_, AppState>,
    instance_id: String,
    index: usize,
) -> Result<Vec<ServerEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    servers::delete_server(&instance, &paths, index)
}

#[tauri::command]
pub async fn ping_server(address: String) -> Result<servers::ServerStatus> {
    servers::ping_server(&address).await
}


#[tauri::command]
pub fn list_screenshots(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Vec<misc::FileEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    misc::list_screenshots(&instance, &paths)
}

#[tauri::command]
pub fn screenshot_thumbnail(
    state: State<'_, AppState>,
    instance_id: String,
    path: String,
) -> Result<String> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    misc::screenshot_thumbnail(&instance, &paths, &path)
}

#[tauri::command]
pub fn list_logs(state: State<'_, AppState>, instance_id: String) -> Result<Vec<misc::FileEntry>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    misc::list_logs(&instance, &paths)
}

#[tauri::command]
pub fn read_log(state: State<'_, AppState>, instance_id: String, path: String) -> Result<String> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let base = paths.instance_dir(&instance.id);
    let candidate = PathBuf::from(&path);
    if !candidate.starts_with(&base) {
        return Err(AppError::new("path", "Файл не принадлежит этой сборке"));
    }
    misc::read_text_tail(&candidate, 30_000)
}

#[tauri::command]
pub fn delete_log(state: State<'_, AppState>, instance_id: String, path: String) -> Result<()> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let base = paths.instance_dir(&instance.id);
    let candidate = PathBuf::from(&path);
    if !candidate.starts_with(&base) {
        return Err(AppError::new("path", "Файл не принадлежит этой сборке"));
    }
    misc::delete_file(&candidate)
}

#[tauri::command]
pub async fn upload_log(
    state: State<'_, AppState>,
    instance_id: String,
    path: String,
) -> Result<String> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let base = paths.instance_dir(&instance.id);
    let candidate = PathBuf::from(&path);
    if !candidate.starts_with(&base) {
        return Err(AppError::new("path", "Файл не принадлежит этой сборке"));
    }
    let content = misc::read_text_tail(&candidate, 40_000)?;
    crate::logs::upload_to_mclogs(&state.client(), &content).await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashReport {
    pub path: Option<String>,
    pub content: Option<String>,
    pub hints: Vec<crate::logs::CrashHint>,
}

#[tauri::command]
pub fn latest_crash_report(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<CrashReport> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let game_dir = instance.game_dir(&paths);
    let Some(path) = crate::logs::latest_crash_report(&game_dir) else {
        return Ok(CrashReport {
            path: None,
            content: None,
            hints: Vec::new(),
        });
    };
    let content = misc::read_text_tail(&path, 4000).unwrap_or_default();
    let lines: Vec<String> = content.lines().map(|line| line.to_string()).collect();
    Ok(CrashReport {
        path: Some(path.to_string_lossy().to_string()),
        hints: crate::logs::analyze(&lines),
        content: Some(content),
    })
}

#[tauri::command]
pub async fn export_crash_report(
    state: State<'_, AppState>,
    instance_id: String,
    destination: String,
) -> Result<String> {
    let paths = state.paths();
    let settings = state.settings();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let destination = PathBuf::from(destination);
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let file = std::fs::File::create(&destination)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let memory = {
        use sysinfo::System;
        let mut system = System::new();
        system.refresh_memory();
        system.total_memory() / 1024 / 1024
    };
    let javas = crate::java::list_java().await;
    let java_block = javas
        .iter()
        .map(|java| {
            format!(
                "Java {} ({}) — {}",
                java.major,
                java.vendor,
                java.path
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let summary = format!(
        "Lunex Launcher {version}\nОС: {os} ({arch})\nRAM: {memory} МБ\n\
         Сборка: {name} ({id})\nMinecraft: {game}\nЗагрузчик: {loader} {loader_version}\n\
         Версия: {version_id}\nПамять: {min}–{max} МБ\nJava в сборке: {java}\n\n\
         Обнаруженные Java:\n{java_block}\n",
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        memory = memory,
        name = instance.name,
        id = instance.id,
        game = instance.game_version,
        loader = instance.loader.kind,
        loader_version = instance.loader.version,
        version_id = instance.version_id,
        min = instance.settings.memory_min_mb,
        max = instance.settings.memory_max_mb,
        java = if instance.settings.java_path.is_empty() {
            "авто".to_string()
        } else {
            instance.settings.java_path.clone()
        },
        java_block = if java_block.is_empty() {
            "не найдены".to_string()
        } else {
            java_block
        },
    );
    zip_add_text(&mut zip, "system.txt", &summary, options)?;

    if let Ok(raw) = std::fs::read_to_string(instances::instance_file(&paths, &instance.id)) {
        zip_add_text(&mut zip, "instance.json", &raw, options)?;
    }

    let mods = mods::list_mods(&instance, &paths).unwrap_or_default();
    let mut mod_lines = String::new();
    for item in &mods {
        mod_lines.push_str(&format!(
            "[{}] {} {} — {}\n",
            if item.enabled { "ON " } else { "OFF" },
            item.title,
            item.version,
            item.file_name
        ));
    }
    zip_add_text(
        &mut zip,
        "mods.txt",
        if mod_lines.is_empty() {
            "Моды не установлены"
        } else {
            &mod_lines
        },
        options,
    )?;

    let log_dir = paths.instance_dir(&instance.id).join("logs");
    if let Ok(raw) = std::fs::read_to_string(log_dir.join("latest.log")) {
        zip_add_text(&mut zip, "logs/latest.log", &raw, options)?;
    }
    let newest_session = std::fs::read_dir(&log_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().starts_with("game-"))
                .unwrap_or(false)
        })
        .max_by_key(|path| {
            std::fs::metadata(path)
                .and_then(|meta| meta.modified())
                .ok()
        });
    if let Some(session) = newest_session {
        if let Ok(raw) = std::fs::read_to_string(&session) {
            zip_add_text(&mut zip, "logs/session.log", &raw, options)?;
        }
    }

    if let Some(crash) = crate::logs::latest_crash_report(&instance.game_dir(&paths)) {
        if let Ok(raw) = std::fs::read_to_string(&crash) {
            zip_add_text(&mut zip, "crash-report.txt", &raw, options)?;
        }
    }

    let mut safe_settings = settings;
    safe_settings.curseforge_api_key.clear();
    safe_settings.microsoft_client_id.clear();
    safe_settings.proxy.clear();
    if let Ok(raw) = serde_json::to_string_pretty(&safe_settings) {
        zip_add_text(&mut zip, "settings.json", &raw, options)?;
    }

    zip.finish()?;
    Ok(destination.to_string_lossy().to_string())
}

fn zip_add_text(
    zip: &mut zip::ZipWriter<std::fs::File>,
    name: &str,
    content: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    zip.start_file(name, options)?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

#[tauri::command]
pub fn scan_other_launchers() -> Result<Vec<instances::import::ImportCandidate>> {
    Ok(instances::import::scan_candidates())
}

#[tauri::command]
pub async fn import_other_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    candidate_id: String,
    name: Option<String>,
) -> Result<Instance> {
    let paths = state.paths();
    let instance = instances::import::import_candidate(
        &app,
        &state,
        &paths,
        &candidate_id,
        name.as_deref(),
    )
    .await?;
    let _ = app.emit("instances:changed", ());
    Ok(instance)
}

pub fn ensure_inside(base: &Path, path: &Path) -> Result<()> {
    if !path.starts_with(base) {
        return Err(AppError::new("path", "Путь вне папки сборки"));
    }
    Ok(())
}
