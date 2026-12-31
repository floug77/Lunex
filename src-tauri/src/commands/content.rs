
use crate::content::{self, modpack, ProjectDetail, ProjectVersion, SearchQuery, SearchResult};
use crate::error::{AppError, Result};
use crate::instances;
use crate::state::AppState;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModpackInstallResult {
    pub instance: instances::Instance,
    pub manual: Vec<content::ManualFile>,
}

#[tauri::command]
pub async fn search_content(
    state: State<'_, AppState>,
    query: SearchQuery,
) -> Result<SearchResult> {
    let settings = state.settings();
    let http = state.client();
    let mut query = query;
    query.project_type = content::normalize_kind(&query.project_type);
    query.limit = query.limit.clamp(1, 50);

    if query.source == "all" {
        let modrinth = content::provider(&http, &settings, "modrinth")?;
        let mut combined = modrinth.search(&query).await?;
        let mut warning = None;
        match content::provider(&http, &settings, "curseforge") {
            Ok(curseforge) => match curseforge.search(&query).await {
                Ok(mut second) => {
                    combined.total = combined.total.saturating_add(second.total);
                    combined.hits.append(&mut second.hits);
                }
                Err(error) => {
                    warning = Some(format!("CurseForge: {}", error.log_line()));
                }
            },
            Err(error) => warning = Some(error.log_line()),
        }
        combined.source = "all".into();
        if warning.is_some() {
            combined.warning = warning;
        }
        return Ok(combined);
    }

    let provider = content::provider(&http, &settings, &query.source)?;
    provider.search(&query).await
}

#[tauri::command]
pub async fn get_project(
    state: State<'_, AppState>,
    source: String,
    project_id: String,
) -> Result<ProjectDetail> {
    let settings = state.settings();
    let http = state.client();
    content::provider(&http, &settings, &source)?
        .project(&project_id)
        .await
}

#[tauri::command]
pub async fn get_project_versions(
    state: State<'_, AppState>,
    source: String,
    project_id: String,
    game_version: Option<String>,
    loader: Option<String>,
    kind: String,
) -> Result<Vec<ProjectVersion>> {
    let settings = state.settings();
    let http = state.client();
    let kind = content::normalize_kind(&kind);
    content::provider(&http, &settings, &source)?
        .versions(
            &project_id,
            game_version.as_deref().filter(|value| !value.is_empty()),
            loader.as_deref().filter(|value| !value.is_empty() && *value != "vanilla"),
            &kind,
        )
        .await
}

#[tauri::command]
pub async fn install_content(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    source: String,
    project_id: String,
    version_id: Option<String>,
    kind: String,
    world: Option<String>,
) -> Result<content::InstallOutcome> {
    let kind = content::normalize_kind(&kind);
    if kind == "modpack" {
        return Err(AppError::new(
            "kind",
            "Модпак устанавливается отдельной командой install_modpack",
        ));
    }
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let outcome = content::install_project(
        &app,
        state.inner(),
        &instance,
        &paths,
        &source,
        &project_id,
        version_id.as_deref(),
        &kind,
        world.as_deref(),
    )
    .await?;
    let _ = app.emit("mods:changed", &instance_id);
    Ok(outcome)
}

#[tauri::command]
pub async fn install_modpack(
    app: AppHandle,
    state: State<'_, AppState>,
    source: String,
    project_id: String,
    version_id: Option<String>,
    name: Option<String>,
) -> Result<ModpackInstallResult> {
    let settings = state.settings();
    let http = state.client();
    let provider = content::provider(&http, &settings, &source)?;
    let version = match version_id {
        Some(id) => provider.version(&project_id, &id).await?,
        None => provider
            .versions(&project_id, None, None, "modpack")
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| AppError::not_found("У модпака нет доступных версий"))?,
    };
    let file = version
        .primary_file()
        .cloned()
        .ok_or_else(|| AppError::new("no_file", "У версии модпака нет файлов"))?;
    let url = file.url.clone().ok_or_else(|| {
        AppError::new(
            "manual_download",
            "Автор запретил сторонние загрузки. Скачайте модпак вручную и перетащите .mrpack или .zip в окно лаунчера.",
        )
    })?;
    let paths = state.paths();
    let archive =
        modpack::download_modpack_archive(&http, &paths, &url, &file.filename).await?;
    let result = install_archive(&app, state.inner(), &paths, &archive, name.as_deref()).await;
    let _ = std::fs::remove_file(&archive);
    let result = result?;
    let _ = app.emit("instances:changed", ());
    Ok(result)
}

#[tauri::command]
pub async fn install_modpack_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    name: Option<String>,
) -> Result<ModpackInstallResult> {
    let paths = state.paths();
    let archive = PathBuf::from(&path);
    if !archive.is_file() {
        return Err(AppError::not_found(format!(
            "Файл модпака не найден: {}",
            archive.display()
        )));
    }
    let result = install_archive(&app, state.inner(), &paths, &archive, name.as_deref()).await?;
    let _ = app.emit("instances:changed", ());
    Ok(result)
}

async fn install_archive(
    app: &AppHandle,
    state: &AppState,
    paths: &crate::state::paths::Paths,
    archive: &std::path::Path,
    name: Option<&str>,
) -> Result<ModpackInstallResult> {
    if modpack::inspect_mrpack(archive).is_ok() {
        let instance = modpack::install_mrpack(app, state, paths, archive, name).await?;
        return Ok(ModpackInstallResult {
            instance,
            manual: Vec::new(),
        });
    }
    if modpack::inspect_curseforge(archive).is_ok() {
        let (instance, manual) =
            modpack::install_curseforge_zip(app, state, paths, archive, name).await?;
        return Ok(ModpackInstallResult { instance, manual });
    }
    Err(AppError::new(
        "modpack",
        "Не удалось распознать формат архива. Поддерживаются .mrpack и CurseForge zip.",
    ))
}

#[tauri::command]
pub fn export_modpack(
    state: State<'_, AppState>,
    instance_id: String,
    format: String,
    destination: String,
) -> Result<String> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let destination = PathBuf::from(destination);
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match format.as_str() {
        "mrpack" | "modrinth" => {
            modpack::export_mrpack(state.inner(), &instance, &paths, &destination)?
        }
        "curseforge" | "cf" => {
            modpack::export_curseforge(state.inner(), &instance, &paths, &destination)?
        }
        other => {
            return Err(AppError::new(
                "format",
                format!("Неизвестный формат экспорта: {other}"),
            ))
        }
    }
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
pub fn inspect_modpack(path: String) -> Result<modpack::ModpackInfo> {
    let path = PathBuf::from(path);
    modpack::inspect_mrpack(&path).or_else(|_| modpack::inspect_curseforge(&path))
}

#[tauri::command]
pub fn pickup_downloads(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    kind: String,
    expected: Option<Vec<String>>,
    world: Option<String>,
) -> Result<Vec<String>> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let kind = content::normalize_kind(&kind);
    let copied = content::pickup_from_downloads(
        &instance,
        &paths,
        &kind,
        &expected.unwrap_or_default(),
        world.as_deref(),
    )?;
    if !copied.is_empty() {
        let _ = app.emit("mods:changed", &instance_id);
    }
    Ok(copied)
}
