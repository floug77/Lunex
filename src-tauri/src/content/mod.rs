
pub mod curseforge;
pub mod migration;
pub mod mod_backups;
pub mod modpack;
pub mod modrinth;
pub mod updates;

use crate::download::{download_many, DownloadFile};
use crate::error::{AppError, Result};
use crate::instances::content_dir;
use crate::instances::Instance;
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use crate::state::AppState;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub source: String,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub icon_url: Option<String>,
    pub author: String,
    pub downloads: u64,
    pub followers: u64,
    pub categories: Vec<String>,
    pub project_type: String,
    pub updated: Option<String>,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryImage {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub featured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    #[serde(flatten)]
    pub project: ProjectSummary,
    pub body: String,
    pub gallery: Vec<GalleryImage>,
    pub links: Vec<ProjectLink>,
    pub license: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentFile {
    pub url: Option<String>,
    pub filename: String,
    pub size: u64,
    pub primary: bool,
    pub sha1: Option<String>,
    pub sha512: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub kind: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectVersion {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    pub changelog: Option<String>,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub date_published: Option<String>,
    pub downloads: u64,
    pub files: Vec<ContentFile>,
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub version_type: Option<String>,
}

impl ProjectVersion {
    pub fn primary_file(&self) -> Option<&ContentFile> {
        self.files
            .iter()
            .find(|file| file.primary)
            .or_else(|| self.files.first())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub query: String,
    pub source: String,
    pub project_type: String,
    pub game_version: Option<String>,
    pub loader: Option<String>,
    pub category: Option<String>,
    pub sort: String,
    pub offset: u32,
    pub limit: u32,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            query: String::new(),
            source: "modrinth".into(),
            project_type: "mod".into(),
            game_version: None,
            loader: None,
            category: None,
            sort: "relevance".into(),
            offset: 0,
            limit: 20,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub hits: Vec<ProjectSummary>,
    pub total: u64,
    pub offset: u32,
    pub source: String,
    pub warning: Option<String>,
}

#[async_trait]
pub trait ContentProvider: Send + Sync {
    fn source(&self) -> &'static str;
    async fn search(&self, query: &SearchQuery) -> Result<SearchResult>;
    async fn project(&self, id: &str) -> Result<ProjectDetail>;
    async fn versions(
        &self,
        project_id: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
        project_type: &str,
    ) -> Result<Vec<ProjectVersion>>;
    async fn version(&self, project_id: &str, version_id: &str) -> Result<ProjectVersion>;
    fn project_url(&self, project: &ProjectSummary) -> String;
}

pub fn provider(
    http: &reqwest::Client,
    settings: &Settings,
    source: &str,
) -> Result<Box<dyn ContentProvider>> {
    match source {
        "modrinth" => Ok(Box::new(modrinth::ModrinthProvider::new(
            http.clone(),
            settings.modrinth_user_agent.clone(),
        ))),
        "curseforge" => {
            let key = settings.curseforge_api_key.trim();
            if key.is_empty() {
                return Err(AppError::new(
                    "curseforge_key_missing",
                    "Для CurseForge нужен API-ключ. Получите его на console.curseforge.com и добавьте в настройках лаунчера.",
                ));
            }
            Ok(Box::new(curseforge::CurseForgeProvider::new(
                http.clone(),
                key.to_string(),
            )))
        }
        other => Err(AppError::new(
            "source",
            format!("Неизвестный источник контента: {other}"),
        )),
    }
}

pub fn project_type_plural(kind: &str) -> &'static str {
    match kind {
        "modpack" => "modpacks",
        "resourcepack" => "resource-packs",
        "shader" => "shaders",
        "datapack" => "data-packs",
        "plugin" => "plugins",
        _ => "mods",
    }
}

pub fn normalize_kind(kind: &str) -> String {
    match kind {
        "modpack" | "modpacks" => "modpack",
        "resourcepack" | "resourcepacks" => "resourcepack",
        "shader" | "shaders" => "shader",
        "datapack" | "datapacks" => "datapack",
        "plugin" | "plugins" => "plugin",
        _ => "mod",
    }
    .to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledItem {
    pub title: String,
    pub file_name: String,
    pub version: String,
    pub source: String,
    pub project_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualFile {
    pub project_id: String,
    pub title: String,
    pub file_name: String,
    pub url: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOutcome {
    pub installed: Vec<InstalledItem>,
    pub manual: Vec<ManualFile>,
    pub skipped: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
pub async fn install_project(
    app: &AppHandle,
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    source: &str,
    project_id: &str,
    version_id: Option<&str>,
    kind: &str,
    world: Option<&str>,
) -> Result<InstallOutcome> {
    let settings = state.settings();
    let http = state.client();
    let provider = provider(&http, &settings, source)?;
    let mut outcome = InstallOutcome {
        installed: Vec::new(),
        manual: Vec::new(),
        skipped: Vec::new(),
    };
    let mut visited = std::collections::HashSet::new();
    install_recursive(
        app,
        state,
        instance,
        paths,
        provider.as_ref(),
        project_id,
        version_id,
        kind,
        world,
        0,
        &mut outcome,
        &mut visited,
    )
    .await?;
    Ok(outcome)
}

#[allow(clippy::too_many_arguments)]
async fn install_recursive(
    app: &AppHandle,
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    provider: &dyn ContentProvider,
    project_id: &str,
    version_id: Option<&str>,
    kind: &str,
    world: Option<&str>,
    depth: u32,
    outcome: &mut InstallOutcome,
    visited: &mut std::collections::HashSet<String>,
) -> Result<()> {
    if depth > 5 || !visited.insert(project_id.to_string()) {
        return Ok(());
    }
    let settings = state.settings();
    let http = state.client();

    {
        let connection = state.db.lock();
        let installed = crate::state::db::list_content(&connection, &instance.id)?;
        if installed
            .iter()
            .any(|item| item.project_id == project_id && item.kind == kind)
        {
            return Ok(());
        }
    }

    let loader = if instance.loader.is_vanilla() {
        None
    } else {
        Some(instance.loader.kind.clone())
    };
    let version = match version_id {
        Some(id) => provider.version(project_id, id).await?,
        None => {
            let versions = provider
                .versions(
                    project_id,
                    Some(&instance.game_version),
                    loader.as_deref(),
                    kind,
                )
                .await?;
            versions
                .into_iter()
                .find(|version| {
                    version.game_versions.is_empty()
                        || version
                            .game_versions
                            .iter()
                            .any(|g| g == &instance.game_version)
                })
                .ok_or_else(|| {
                    AppError::new(
                        "no_compatible_version",
                        format!(
                            "Нет версии, совместимой с Minecraft {} и загрузчиком {}",
                            instance.game_version,
                            instance.loader.kind
                        ),
                    )
                })?
        }
    };

    let Some(file) = version.primary_file().cloned() else {
        return Err(AppError::new("no_file", "У версии нет файлов для скачивания"));
    };

    if file.url.is_none() {
        let project = provider.project(project_id).await?;
        outcome.manual.push(ManualFile {
            project_id: project_id.to_string(),
            title: project.project.name.clone(),
            file_name: file.filename.clone(),
            url: provider.project_url(&project.project),
            reason: "Автор запретил сторонние загрузки. Скачайте файл вручную — лаунчер подхватит его из папки «Загрузки».".into(),
        });
        return Ok(());
    }

    let dir = match kind {
        "datapack" => match world {
            Some(world) if !world.is_empty() => {
                crate::instances::misc::datapacks_dir_for_world(instance, paths, world)
            }
            _ => content_dir(instance, paths, kind),
        },
        _ => content_dir(instance, paths, kind),
    };
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(&file.filename);
    if kind == "mod" && dest.is_file() {
        crate::content::mod_backups::create_auto_backup(
            state,
            instance,
            paths,
            "before_install",
        )?;
    }

    let mut download = DownloadFile::new(file.url.clone().unwrap_or_default(), dest.clone());
    download.sha1 = file.sha1.clone().filter(|s| !s.is_empty());
    download.size = Some(file.size);
    download.label = Some(file.filename.clone());

    download_many(
        app,
        &http,
        &state.downloads,
        vec![download],
        settings.download_threads as usize,
        settings.speed_limit_kbps,
        &format!("Установка {}", file.filename),
    )
    .await?;

    let sha1 = file.sha1.clone().or_else(|| crate::download::sha1_file(&dest).ok());
    {
        let connection = state.db.lock();
        crate::state::db::record_content(
            &connection,
            &crate::state::db::InstalledContent {
                instance_id: instance.id.clone(),
                source: provider.source().to_string(),
                project_id: project_id.to_string(),
                version_id: version.id.clone(),
                kind: kind.to_string(),
                file_name: file.filename.clone(),
                sha1,
                download_url: file.url.clone(),
                title: version.name.clone(),
                installed_at: chrono::Utc::now().timestamp(),
            },
        )?;
    }

    outcome.installed.push(InstalledItem {
        title: version.name.clone(),
        file_name: file.filename.clone(),
        version: version.version_number.clone(),
        source: provider.source().to_string(),
        project_id: project_id.to_string(),
    });

    if !settings.auto_install_dependencies {
        return Ok(());
    }
    for dependency in version
        .dependencies
        .iter()
        .filter(|dep| dep.kind == "required")
    {
        if let Some(dep_project) = &dependency.project_id {
            let dep_version = dependency.version_id.as_deref();
            if let Err(error) = Box::pin(install_recursive(
                app,
                state,
                instance,
                paths,
                provider,
                dep_project,
                dep_version,
                kind,
                world,
                depth + 1,
                outcome,
                visited,
            ))
            .await
            {
                outcome.skipped.push(format!(
                    "{}: {}",
                    dependency.name.clone().unwrap_or_else(|| dep_project.clone()),
                    error.message
                ));
            }
        }
    }
    Ok(())
}

pub fn pickup_from_downloads(
    instance: &Instance,
    paths: &Paths,
    kind: &str,
    expected: &[String],
    world: Option<&str>,
) -> Result<Vec<String>> {
    let Some(base) = directories::UserDirs::new() else {
        return Ok(Vec::new());
    };
    let downloads = base.download_dir().unwrap_or(base.home_dir()).to_path_buf();
    let target_dir = match kind {
        "datapack" => match world {
            Some(world) if !world.is_empty() => {
                crate::instances::misc::datapacks_dir_for_world(instance, paths, world)
            }
            _ => content_dir(instance, paths, kind),
        },
        _ => content_dir(instance, paths, kind),
    };
    std::fs::create_dir_all(&target_dir)?;
    let mut copied = Vec::new();
    let Ok(entries) = std::fs::read_dir(&downloads) else {
        return Ok(copied);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let matches = expected.is_empty()
            || expected
                .iter()
                .any(|expected_name| expected_name.eq_ignore_ascii_case(&name));
        if !matches {
            continue;
        }
        let lower = name.to_lowercase();
        let allowed = match kind {
            "resourcepack" | "shader" => {
                lower.ends_with(".zip") || lower.ends_with(".jar") || entry.path().is_dir()
            }
            "mod" | "datapack" | "plugin" => lower.ends_with(".jar") || lower.ends_with(".zip"),
            _ => lower.ends_with(".jar") || lower.ends_with(".zip"),
        };
        if !allowed {
            continue;
        }
        let dest = target_dir.join(&name);
        if dest.exists() {
            continue;
        }
        if entry.path().is_dir() {
            crate::instances::copy_dir_recursive(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
        copied.push(name);
    }
    Ok(copied)
}

pub fn safe_target(base: &Path, relative: &str) -> Result<std::path::PathBuf> {
    let normalized_relative = relative.replace('\\', "/");
    let candidate = base.join(&normalized_relative);
    let base_norm = crate::state::paths::normalize(base);
    let candidate_norm = crate::state::paths::normalize(&candidate);
    if !candidate_norm.starts_with(&base_norm) {
        return Err(AppError::new(
            "path_escape",
            format!("Недопустимый путь в архиве: {relative}"),
        ));
    }
    Ok(candidate_norm)
}

pub fn extract_zip_to(archive: &Path, target: &Path) -> Result<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)?;
    std::fs::create_dir_all(target)?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let name = name.to_string_lossy().replace('\\', "/");
        let dest = safe_target(target, &name)?;
        if entry.is_dir() {
            std::fs::create_dir_all(&dest)?;
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&dest)?;
        std::io::copy(&mut entry, &mut out)?;
    }
    Ok(())
}
