use crate::content::{modrinth, provider, ContentProvider, Dependency, ProjectVersion};
use crate::download::{download_many, sha1_file, DownloadFile};
use crate::error::{AppError, Result};
use crate::instances::mods::{self, ModEntry, PlaceOutcome};
use crate::instances::{mods_dir, Instance};
use crate::state::db::{self, InstalledContent};
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use crate::state::AppState;
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModMigrationReplacement {
    pub source_file: String,
    pub file_name: String,
    pub title: String,
    pub from_version: Option<String>,
    pub to_version: Option<String>,
    pub source: Option<String>,
    pub overwrote_existing: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModMigrationIssue {
    pub source_file: String,
    pub title: String,
    pub reason: String,
    pub detail: Option<String>,
    pub project_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModMigrationDependency {
    pub source_file: String,
    pub project_id: String,
    pub version_id: Option<String>,
    pub title: String,
    pub version: Option<String>,
    pub file_name: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModMigrationResult {
    pub copied: Vec<String>,
    pub replaced: Vec<ModMigrationReplacement>,
    pub overwritten: Vec<String>,
    pub unchanged: Vec<String>,
    pub moved: Vec<String>,
    pub dependencies: Vec<ModMigrationDependency>,
    pub unresolved_dependencies: Vec<ModMigrationIssue>,
    pub conflicts: Vec<String>,
    pub missing: Vec<String>,
    pub failed: Vec<String>,
    pub unavailable: Vec<ModMigrationIssue>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
struct ResolvedReplacement {
    source: String,
    project_id: String,
    version_id: String,
    version_name: String,
    version_number: String,
    download_url: String,
    file_name: String,
    sha1: Option<String>,
    size: u64,
    dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone)]
struct DependencyRequest {
    parent: String,
    name: Option<String>,
    source: Option<String>,
    project_id: Option<String>,
    version_id: Option<String>,
    mod_id: Option<String>,
}

#[derive(Debug, Clone)]
struct ResolveFailure {
    reason: String,
    detail: Option<String>,
    project_url: Option<String>,
}

impl ResolveFailure {
    fn new(reason: &str, detail: Option<String>) -> Self {
        Self {
            reason: reason.to_string(),
            detail,
            project_url: None,
        }
    }
}

fn normalize_loader(loader: &str) -> String {
    let value = loader.trim().to_lowercase();
    if value.is_empty() {
        "vanilla".to_string()
    } else {
        value
    }
}

pub(crate) fn mod_loaders_compatible(loaders: &[String], target_loader: &str) -> bool {
    let target = normalize_loader(target_loader);
    if target == "vanilla" || loaders.is_empty() {
        return true;
    }
    loaders.iter().any(|item| {
        let item = item.trim().to_lowercase();
        item == target || (target == "quilt" && item == "fabric")
    })
}

pub(crate) fn catalog_version_matches(
    version: &ProjectVersion,
    target_loader: &str,
    target_game_version: &str,
) -> bool {
    let game_ok = version.game_versions.is_empty()
        || version
            .game_versions
            .iter()
            .any(|value| value.trim() == target_game_version.trim());
    game_ok && mod_loaders_compatible(&version.loaders, target_loader)
}

pub(crate) fn pick_compatible_version(
    versions: Vec<ProjectVersion>,
    target_loader: &str,
    target_game_version: &str,
) -> Option<ProjectVersion> {
    let mut compatible: Vec<ProjectVersion> = versions
        .into_iter()
        .filter(|version| {
            catalog_version_matches(version, target_loader, target_game_version)
                && version.primary_file().is_some()
        })
        .collect();
    compatible.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    compatible.into_iter().next()
}

pub(crate) fn jar_entry_compatibility(
    entry: &ModEntry,
    target_loader: &str,
    target_game_version: &str,
) -> Option<bool> {
    let target_loader = normalize_loader(target_loader);
    let mut known = false;
    if target_loader != "vanilla" && !entry.loaders.is_empty() {
        known = true;
        if !mod_loaders_compatible(&entry.loaders, &target_loader) {
            return Some(false);
        }
    }
    if let Some(requirement) = entry
        .minecraft_requirement
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        known = true;
        if !mods::requirement_allows(requirement, target_game_version) {
            return Some(false);
        }
    }
    if known {
        Some(true)
    } else {
        None
    }
}

pub(crate) fn sanitize_mod_file_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('.')
        || trimmed.contains(['/', '\\', '\0'])
        || !trimmed.ends_with(".jar")
    {
        return None;
    }
    let path = Path::new(trimmed);
    let mut components = path.components();
    match (components.next(), components.next()) {
        (Some(std::path::Component::Normal(_)), None) => Some(trimmed.to_string()),
        _ => None,
    }
}

pub(crate) fn desired_mod_file_name(catalog_name: &str, disabled: bool) -> Option<String> {
    let sanitized = sanitize_mod_file_name(catalog_name)?;
    let result = if disabled {
        format!("{sanitized}.disabled")
    } else {
        sanitized
    };
    if mods::is_mod_file_name(&result) {
        Some(result)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Precheck {
    Proceed,
    Unchanged,
    Conflict,
}

fn file_has_sha1(path: &Path, expected: &str) -> bool {
    sha1_file(path)
        .map(|actual| actual.eq_ignore_ascii_case(expected))
        .unwrap_or(false)
}

fn precheck_download_target(
    target_dir: &Path,
    file_name: &str,
    expected_sha1: Option<&str>,
    overwrite: bool,
) -> Precheck {
    let Some(expected) = expected_sha1.filter(|value| !value.is_empty()) else {
        return Precheck::Proceed;
    };
    let target_path = target_dir.join(file_name);
    if target_path.is_file() {
        if file_has_sha1(&target_path, expected) {
            return Precheck::Unchanged;
        }
        if !overwrite {
            return Precheck::Conflict;
        }
        return Precheck::Proceed;
    }
    if let Some(counterpart) = mods::counterpart_file_name(file_name)
        .map(|name| target_dir.join(name))
        .filter(|path| path.is_file())
    {
        if file_has_sha1(&counterpart, expected) {
            return Precheck::Proceed;
        }
        if !overwrite {
            return Precheck::Conflict;
        }
    }
    Precheck::Proceed
}

fn find_source_record<'a>(
    records: &'a [InstalledContent],
    entry: &ModEntry,
    sha1: Option<&str>,
) -> Option<&'a InstalledContent> {
    records.iter().find(|item| {
        let sha_match = sha1
            .map(|hash| {
                item.sha1
                    .as_deref()
                    .map(|value| value.eq_ignore_ascii_case(hash))
                    .unwrap_or(false)
            })
            .unwrap_or(false);
        let name_match = item.file_name == entry.file_name
            || item.file_name == entry.file_name.trim_end_matches(".disabled");
        sha_match || name_match
    })
}

fn push_candidate(candidates: &mut Vec<(String, String)>, source: &str, project_id: &str) {
    let source = source.trim().to_lowercase();
    let project_id = project_id.trim();
    if source.is_empty() || project_id.is_empty() {
        return;
    }
    if !candidates
        .iter()
        .any(|(item_source, item_project)| item_source == &source && item_project == project_id)
    {
        candidates.push((source, project_id.to_string()));
    }
}

fn failure_from_error(error: &AppError) -> ResolveFailure {
    let reason = match error.code.as_str() {
        "curseforge_key_missing" | "curseforge_key" => "curseforge_key_missing",
        _ => "lookup_failed",
    };
    ResolveFailure::new(reason, Some(error.message.clone()))
}

fn manual_failure(detail: String, project_url: Option<String>) -> ResolveFailure {
    ResolveFailure {
        reason: "manual_download".into(),
        detail: Some(detail),
        project_url,
    }
}

fn select_failure(failures: Vec<ResolveFailure>) -> ResolveFailure {
    for reason in ["manual_download", "curseforge_key_missing", "lookup_failed"] {
        if let Some(found) = failures.iter().find(|failure| failure.reason == reason) {
            return found.clone();
        }
    }
    failures.into_iter().next().unwrap_or_else(|| {
        ResolveFailure::new("no_compatible_version", None)
    })
}

fn normalize_source(value: &str) -> String {
    value.trim().to_lowercase()
}

async fn resolve_provider_version(
    provider: &dyn ContentProvider,
    source: &str,
    project_id: &str,
    version: ProjectVersion,
) -> std::result::Result<Option<ResolvedReplacement>, ResolveFailure> {
    let version_name = if version.name.trim().is_empty() {
        version.version_number.clone()
    } else {
        version.name.clone()
    };
    let version_number = if version.version_number.trim().is_empty() {
        version_name.clone()
    } else {
        version.version_number.clone()
    };
    let Some(file) = version.primary_file().cloned() else {
        return Ok(None);
    };
    let Some(url) = file
        .url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(str::to_string)
    else {
        let project_url = provider
            .project(project_id)
            .await
            .ok()
            .map(|detail| provider.project_url(&detail.project));
        return Err(manual_failure(version_name, project_url));
    };
    Ok(Some(ResolvedReplacement {
        source: normalize_source(source),
        project_id: project_id.to_string(),
        version_id: version.id.clone(),
        version_name,
        version_number,
        download_url: url,
        file_name: file.filename.clone(),
        sha1: file.sha1.clone().filter(|value| !value.is_empty()),
        size: file.size,
        dependencies: version.dependencies.clone(),
    }))
}

async fn resolve_candidate(
    http: &reqwest::Client,
    settings: &Settings,
    source: &str,
    project_id: &str,
    requested_version_id: Option<&str>,
    target_loader: &str,
    target_game_version: &str,
) -> std::result::Result<Option<ResolvedReplacement>, ResolveFailure> {
    let provider = provider(http, settings, source).map_err(|error| failure_from_error(&error))?;
    let selected = if let Some(version_id) = requested_version_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        match provider.version(project_id, version_id).await {
            Ok(version)
                if catalog_version_matches(&version, target_loader, target_game_version)
                    && version.primary_file().is_some() =>
            {
                Some(version)
            }
            _ => None,
        }
    } else {
        None
    };
    let version = match selected {
        Some(version) => version,
        None => {
            let versions = provider
                .versions(project_id, Some(target_game_version), None, "mod")
                .await
                .map_err(|error| failure_from_error(&error))?;
            match pick_compatible_version(versions, target_loader, target_game_version) {
                Some(version) => version,
                None => return Ok(None),
            }
        }
    };
    resolve_provider_version(provider.as_ref(), source, project_id, version).await
}

fn catalog_dependency_requests(
    parent: &str,
    source: &str,
    dependencies: &[Dependency],
) -> Vec<DependencyRequest> {
    let mut requests = Vec::new();
    for dependency in dependencies
        .iter()
        .filter(|dependency| dependency.kind.trim().eq_ignore_ascii_case("required"))
    {
        let project_id = dependency
            .project_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let version_id = dependency
            .version_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        if project_id.is_none() && version_id.is_none() {
            continue;
        }
        requests.push(DependencyRequest {
            parent: parent.to_string(),
            name: dependency.name.clone(),
            source: Some(normalize_source(source)),
            project_id,
            version_id,
            mod_id: None,
        });
    }
    requests
}

fn local_dependency_requests(parent: &str, dependencies: &[String]) -> Vec<DependencyRequest> {
    dependencies
        .iter()
        .map(|dependency| dependency.trim())
        .filter(|dependency| !dependency.is_empty())
        .map(|dependency| DependencyRequest {
            parent: parent.to_string(),
            name: None,
            source: None,
            project_id: None,
            version_id: None,
            mod_id: Some(dependency.to_string()),
        })
        .collect()
}

fn bundled_dependency(id: &str) -> bool {
    matches!(
        id,
        "minecraft"
            | "java"
            | "fabricloader"
            | "fabric-loader"
            | "quilt_loader"
            | "forge"
            | "neoforge"
            | "mixinextras"
            | "mixinextras-fabric"
    )
}

fn record_copied_content(
    state: &AppState,
    target: &Instance,
    target_file_name: &str,
    sha1: Option<&str>,
    source_record: Option<&InstalledContent>,
    hash_version: Option<&ProjectVersion>,
) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    let item = if let Some(record) = source_record {
        let mut copy = record.clone();
        copy.instance_id = target.id.clone();
        copy.file_name = target_file_name.to_string();
        if copy.sha1.is_none() {
            copy.sha1 = sha1.map(str::to_string);
        }
        copy.installed_at = now;
        copy
    } else if let Some(version) = hash_version {
        let file = version.primary_file();
        InstalledContent {
            instance_id: target.id.clone(),
            source: "modrinth".into(),
            project_id: version.project_id.clone(),
            version_id: version.id.clone(),
            kind: "mod".into(),
            file_name: target_file_name.to_string(),
            sha1: sha1
                .map(str::to_string)
                .or_else(|| file.and_then(|item| item.sha1.clone())),
            download_url: file.and_then(|item| item.url.clone()),
            title: if version.name.trim().is_empty() {
                version.version_number.clone()
            } else {
                version.name.clone()
            },
            installed_at: now,
        }
    } else {
        return Ok(());
    };
    let connection = state.db.lock();
    db::record_content(&connection, &item)?;
    if let Some(counterpart) = mods::counterpart_file_name(target_file_name) {
        let _ = db::remove_content(&connection, &target.id, &counterpart);
    }
    Ok(())
}

fn record_replacement_content(
    state: &AppState,
    target: &Instance,
    file_name: &str,
    replacement: &ResolvedReplacement,
    sha1: Option<&str>,
) -> Result<()> {
    let connection = state.db.lock();
    db::record_content(
        &connection,
        &InstalledContent {
            instance_id: target.id.clone(),
            source: replacement.source.clone(),
            project_id: replacement.project_id.clone(),
            version_id: replacement.version_id.clone(),
            kind: "mod".into(),
            file_name: file_name.to_string(),
            sha1: sha1
                .map(str::to_string)
                .or_else(|| replacement.sha1.clone()),
            download_url: Some(replacement.download_url.clone()),
            title: if replacement.version_name.trim().is_empty() {
                replacement.version_number.clone()
            } else {
                replacement.version_name.clone()
            },
            installed_at: chrono::Utc::now().timestamp(),
        },
    )?;
    if let Some(counterpart) = mods::counterpart_file_name(file_name) {
        let _ = db::remove_content(&connection, &target.id, &counterpart);
    }
    Ok(())
}

enum CatalogPlacement {
    Installed {
        sha1: Option<String>,
    },
    Unchanged {
        sha1: Option<String>,
    },
    Conflict,
}

async fn install_resolved_replacement(
    app: &AppHandle,
    state: &AppState,
    target_dir: &Path,
    http: &reqwest::Client,
    settings: &Settings,
    replacement: &ResolvedReplacement,
    desired_name: &str,
    overwrite: bool,
) -> Result<CatalogPlacement> {
    let expected_sha1 = replacement.sha1.as_deref().filter(|value| !value.is_empty());
    match precheck_download_target(target_dir, desired_name, expected_sha1, overwrite) {
        Precheck::Conflict => return Ok(CatalogPlacement::Conflict),
        Precheck::Unchanged => {
            return Ok(CatalogPlacement::Unchanged {
                sha1: expected_sha1.map(str::to_string),
            })
        }
        Precheck::Proceed => {}
    }

    let temp_path = target_dir.join(format!(".lunex-migrate-{}.tmp", uuid::Uuid::new_v4()));
    let mut download = DownloadFile::new(replacement.download_url.clone(), temp_path.clone());
    download.sha1 = expected_sha1.map(str::to_string);
    download.size = Some(replacement.size);
    download.label = Some(desired_name.trim_end_matches(".disabled").to_string());
    if let Err(error) = download_many(
        app,
        http,
        &state.downloads,
        vec![download],
        settings.download_threads as usize,
        settings.speed_limit_kbps,
        &format!("Миграция {}", replacement.version_name),
    )
    .await
    {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error);
    }
    let actual_sha1 = sha1_file(&temp_path)
        .ok()
        .or_else(|| expected_sha1.map(str::to_string));
    let placement = mods::place_mod_file(
        &temp_path,
        actual_sha1.as_deref(),
        target_dir,
        desired_name,
        overwrite,
    );
    let _ = std::fs::remove_file(&temp_path);
    match placement? {
        PlaceOutcome::Installed { .. } => Ok(CatalogPlacement::Installed {
            sha1: actual_sha1,
        }),
        PlaceOutcome::Unchanged => Ok(CatalogPlacement::Unchanged { sha1: actual_sha1 }),
        PlaceOutcome::Conflict => Ok(CatalogPlacement::Conflict),
    }
}

fn remove_moved_source(
    state: &AppState,
    source: &Instance,
    paths: &Paths,
    file_name: &str,
) -> Result<()> {
    let source_path = mods_dir(source, paths).join(file_name);
    if source_path.is_file() {
        std::fs::remove_file(&source_path).map_err(|error| {
            AppError::io(
                format!("Не удалось удалить исходный файл {file_name}"),
                error,
            )
        })?;
    }
    let connection = state.db.lock();
    let _ = db::remove_content(&connection, &source.id, file_name);
    if let Some(base) = file_name.strip_suffix(".disabled") {
        let _ = db::remove_content(&connection, &source.id, base);
    } else if let Some(counterpart) = mods::counterpart_file_name(file_name) {
        let _ = db::remove_content(&connection, &source.id, &counterpart);
    }
    Ok(())
}

fn finish_moved_source(
    state: &AppState,
    source: &Instance,
    paths: &Paths,
    file_name: &str,
    delete_source: bool,
    result: &mut ModMigrationResult,
) {
    if !delete_source {
        return;
    }
    match remove_moved_source(state, source, paths, file_name) {
        Ok(()) => result.moved.push(file_name.to_string()),
        Err(error) => result.warnings.push(format!(
            "Не удалось удалить исходный мод {file_name}: {}",
            error.message
        )),
    }
}

#[allow(clippy::too_many_arguments)]
async fn install_migration_dependencies(
    app: &AppHandle,
    state: &AppState,
    target: &Instance,
    paths: &Paths,
    target_dir: &Path,
    settings: &Settings,
    http: &reqwest::Client,
    target_loader: &str,
    overwrite: bool,
    roots: Vec<DependencyRequest>,
    result: &mut ModMigrationResult,
) -> Result<()> {
    let target_entries = mods::list_mods(target, paths)?;
    let target_records = {
        let connection = state.db.lock();
        db::list_content(&connection, &target.id)?
    };
    let mut installed_mod_ids: HashSet<String> = target_entries
        .iter()
        .filter_map(|entry| entry.mod_id.as_deref())
        .map(|id| id.trim().to_lowercase())
        .filter(|id| !id.is_empty())
        .collect();
    let mut installed_projects: HashSet<(String, String)> = target_records
        .iter()
        .map(|item| {
            (
                normalize_source(&item.source),
                item.project_id.trim().to_string(),
            )
        })
        .filter(|(_, project_id)| !project_id.is_empty())
        .collect();

    let mut target_hashes: Vec<String> = Vec::new();
    for hash in target_entries.iter().filter_map(|entry| entry.sha1.clone()) {
        if !target_hashes
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&hash))
        {
            target_hashes.push(hash);
        }
    }
    if !target_hashes.is_empty() {
        match modrinth::versions_by_hash_map(http, &settings.modrinth_user_agent, &target_hashes)
            .await
        {
            Ok(map) => {
                for version in map.values() {
                    if !version.project_id.trim().is_empty() {
                        installed_projects
                            .insert(("modrinth".into(), version.project_id.trim().to_string()));
                    }
                }
            }
            Err(error) => result.warnings.push(format!(
                "Не удалось проверить зависимости целевой сборки через Modrinth: {}",
                error.message
            )),
        }
    }

    let mut queue: VecDeque<DependencyRequest> = roots.into_iter().collect();
    let mut visited_projects: HashSet<(String, String)> = HashSet::new();
    let mut missing_mod_ids: HashSet<String> = HashSet::new();
    let mut processed = 0usize;
    while let Some(mut request) = queue.pop_front() {
        processed += 1;
        if processed > 256 {
            result.warnings.push(
                "Слишком много зависимостей: оставшиеся не были проверены".into(),
            );
            break;
        }

        if request.project_id.is_none() && request.version_id.is_some() {
            let is_modrinth = request
                .source
                .as_deref()
                .map(normalize_source)
                .as_deref()
                == Some("modrinth");
            if is_modrinth {
                if let Some(version_id) = request.version_id.as_deref() {
                    if let Ok(provider) = provider(http, settings, "modrinth") {
                        if let Ok(version) = provider.version("", version_id).await {
                            request.project_id = Some(version.project_id);
                            if request
                                .name
                                .as_deref()
                                .map(str::trim)
                                .unwrap_or("")
                                .is_empty()
                            {
                                request.name = Some(version.name);
                            }
                        }
                    }
                }
            }
        }

        if let (Some(source), Some(project_id)) = (request.source.clone(), request.project_id.clone())
        {
            let project_id = project_id.trim().to_string();
            if project_id.is_empty() {
                continue;
            }
            let source_key = normalize_source(&source);
            if !visited_projects.insert((source_key.clone(), project_id.clone())) {
                continue;
            }
            if installed_projects.contains(&(source_key.clone(), project_id.clone())) {
                continue;
            }
            let display_name = request
                .name
                .clone()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| project_id.clone());
            match resolve_candidate(
                http,
                settings,
                &source,
                &project_id,
                request.version_id.as_deref(),
                target_loader,
                &target.game_version,
            )
            .await
            {
                Ok(Some(replacement)) => {
                    let Some(desired_name) = desired_mod_file_name(&replacement.file_name, false)
                    else {
                        result.unresolved_dependencies.push(ModMigrationIssue {
                            source_file: request.parent.clone(),
                            title: display_name,
                            reason: "dependency_invalid_name".into(),
                            detail: Some(replacement.file_name.clone()),
                            project_url: None,
                        });
                        continue;
                    };
                    match install_resolved_replacement(
                        app,
                        state,
                        target_dir,
                        http,
                        settings,
                        &replacement,
                        &desired_name,
                        overwrite,
                    )
                    .await
                    {
                        Ok(placement) => match placement {
                            CatalogPlacement::Installed { sha1, .. }
                            | CatalogPlacement::Unchanged { sha1 } => {
                                record_replacement_content(
                                    state,
                                    target,
                                    &desired_name,
                                    &replacement,
                                    sha1.as_deref(),
                                )?;
                                installed_projects
                                    .insert((source_key.clone(), project_id.clone()));
                                if let Ok(metadata) =
                                    mods::read_jar_metadata(&target_dir.join(&desired_name))
                                {
                                    if let Some(mod_id) = metadata.mod_id {
                                        let mod_id = mod_id.trim().to_lowercase();
                                        if !mod_id.is_empty() {
                                            installed_mod_ids.insert(mod_id);
                                        }
                                    }
                                }
                                result.dependencies.push(ModMigrationDependency {
                                    source_file: request.parent.clone(),
                                    project_id: project_id.clone(),
                                    version_id: Some(replacement.version_id.clone()),
                                    title: replacement.version_name.clone(),
                                    version: Some(replacement.version_number.clone()),
                                    file_name: desired_name.clone(),
                                    source: Some(replacement.source.clone()),
                                });
                                queue.extend(catalog_dependency_requests(
                                    &replacement.version_name,
                                    &replacement.source,
                                    &replacement.dependencies,
                                ));
                            }
                            CatalogPlacement::Conflict => {
                                result.unresolved_dependencies.push(ModMigrationIssue {
                                    source_file: request.parent.clone(),
                                    title: replacement.version_name,
                                    reason: "dependency_conflict".into(),
                                    detail: Some(desired_name),
                                    project_url: None,
                                });
                            }
                        },
                        Err(error) => {
                            result.unresolved_dependencies.push(ModMigrationIssue {
                                source_file: request.parent.clone(),
                                title: replacement.version_name,
                                reason: "install_failed".into(),
                                detail: Some(error.message),
                                project_url: None,
                            });
                        }
                    }
                }
                Ok(None) => {
                    result.unresolved_dependencies.push(ModMigrationIssue {
                        source_file: request.parent.clone(),
                        title: display_name,
                        reason: "no_compatible_version".into(),
                        detail: Some(format!("{source}: {project_id}")),
                        project_url: None,
                    });
                }
                Err(failure) => {
                    result.unresolved_dependencies.push(ModMigrationIssue {
                        source_file: request.parent.clone(),
                        title: display_name,
                        reason: failure.reason,
                        detail: failure.detail,
                        project_url: failure.project_url,
                    });
                }
            }
        } else if let Some(mod_id) = request.mod_id.clone() {
            let id = mod_id.trim().to_lowercase();
            if id.is_empty() || bundled_dependency(&id) {
                continue;
            }
            if installed_mod_ids.contains(&id) {
                continue;
            }
            if installed_mod_ids.contains("fabric-api") && id.starts_with("fabric-") {
                continue;
            }
            if !missing_mod_ids.insert(id) {
                continue;
            }
            result.unresolved_dependencies.push(ModMigrationIssue {
                source_file: request.parent.clone(),
                title: request
                    .name
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| mod_id.clone()),
                reason: "dependency_unknown".into(),
                detail: Some(mod_id),
                project_url: None,
            });
        }
    }
    Ok(())
}

/// Migrates mods between instances with the same loader. Mods whose installed
/// version is compatible with the target game version are copied as-is; for
/// incompatible mods a compatible version is resolved through Modrinth or
/// CurseForge and downloaded into the target instance instead. When
/// `delete_source` is set, source files are removed only after the target copy
/// or replacement was placed successfully. When `install_dependencies` is set,
/// missing required dependencies are resolved and installed into the target.
#[allow(clippy::too_many_arguments)]
pub async fn migrate_mods(
    app: &AppHandle,
    state: &AppState,
    source: &Instance,
    target: &Instance,
    paths: &Paths,
    file_names: &[String],
    overwrite: bool,
    delete_source: bool,
    install_dependencies: bool,
) -> Result<ModMigrationResult> {
    mods::validate_migration_instances(source, target)?;
    let source_dir = mods_dir(source, paths);
    let target_dir = mods_dir(target, paths);
    std::fs::create_dir_all(&target_dir)?;

    let settings = state.settings();
    let http = state.client();
    let target_loader = mods::loader_kind(target);
    let source_entries: HashMap<String, ModEntry> = mods::list_mods(source, paths)?
        .into_iter()
        .map(|entry| (entry.file_name.clone(), entry))
        .collect();
    let source_content = {
        let connection = state.db.lock();
        db::list_content(&connection, &source.id)?
    };

    let mut result = ModMigrationResult::default();
    let mut hashes: Vec<String> = Vec::new();
    let mut has_existing_request = false;
    for file_name in file_names {
        if !mods::is_mod_file_name(file_name) {
            continue;
        }
        let source_path = source_dir.join(file_name);
        if !source_path.is_file() {
            continue;
        }
        has_existing_request = true;
        let hash = source_entries
            .get(file_name)
            .and_then(|entry| entry.sha1.clone())
            .or_else(|| sha1_file(&source_path).ok());
        if let Some(hash) = hash {
            if !hashes.iter().any(|item| item.eq_ignore_ascii_case(&hash)) {
                hashes.push(hash);
            }
        }
    }

    if has_existing_request {
        crate::content::mod_backups::create_auto_backup(
            state,
            target,
            paths,
            "before_migrate",
        )?;
        if delete_source {
            crate::content::mod_backups::create_auto_backup(
                state,
                source,
                paths,
                "before_migrate_move",
            )?;
        }
    }

    let mut hash_versions: HashMap<String, ProjectVersion> = HashMap::new();
    if !hashes.is_empty() {
        match modrinth::versions_by_hash_map(&http, &settings.modrinth_user_agent, &hashes).await
        {
            Ok(map) => hash_versions = map,
            Err(error) => result.warnings.push(format!(
                "Не удалось проверить совместимость через Modrinth: {}",
                error.message
            )),
        }
    }
    let mut dependency_roots: Vec<DependencyRequest> = Vec::new();

    for file_name in file_names {
        if !mods::is_mod_file_name(file_name) {
            result
                .failed
                .push(format!("{file_name}: некорректное имя файла"));
            continue;
        }
        let source_path = source_dir.join(file_name);
        if !source_path.is_file() {
            result.missing.push(file_name.clone());
            continue;
        }
        let disabled = file_name.ends_with(".disabled");
        let entry = source_entries.get(file_name).cloned().unwrap_or_else(|| {
            let metadata = mods::read_jar_metadata(&source_path).unwrap_or_default();
            ModEntry {
                file_name: file_name.clone(),
                title: metadata.title.unwrap_or_else(|| {
                    file_name
                        .trim_end_matches(".disabled")
                        .trim_end_matches(".jar")
                        .to_string()
                }),
                version: metadata.version.unwrap_or_else(|| "—".into()),
                mod_id: metadata.mod_id,
                enabled: !disabled,
                size: std::fs::metadata(&source_path)
                    .map(|meta| meta.len())
                    .unwrap_or(0),
                sha1: sha1_file(&source_path).ok(),
                icon: None,
                source: None,
                project_id: None,
                installed_version_id: None,
                loaders: metadata.loaders,
                minecraft_requirement: metadata.minecraft_requirement,
                dependencies: metadata.dependencies,
            }
        });
        let source_sha1 = entry
            .sha1
            .clone()
            .or_else(|| sha1_file(&source_path).ok());
        let source_record = find_source_record(&source_content, &entry, source_sha1.as_deref());
        let hash_version = source_sha1
            .as_deref()
            .and_then(|hash| hash_versions.get(&hash.to_lowercase()))
            .cloned();

        let mut candidates: Vec<(String, String)> = Vec::new();
        if let Some(record) = source_record {
            push_candidate(&mut candidates, &record.source, &record.project_id);
        }
        if let Some(version) = &hash_version {
            push_candidate(&mut candidates, "modrinth", &version.project_id);
        }

        let mut current_catalog: Option<ProjectVersion> = hash_version.clone();
        if current_catalog.is_none() {
            if let Some(record) = source_record {
                let source_kind = record.source.trim().to_lowercase();
                if !record.project_id.trim().is_empty() && !record.version_id.trim().is_empty() {
                    let can_query = match source_kind.as_str() {
                        "modrinth" => true,
                        "curseforge" => !settings.curseforge_api_key.trim().is_empty(),
                        _ => false,
                    };
                    if can_query {
                        if let Ok(catalog) = provider(&http, &settings, &source_kind) {
                            if let Ok(version) = catalog
                                .version(&record.project_id, &record.version_id)
                                .await
                            {
                                current_catalog = Some(version);
                            }
                        }
                    }
                }
            }
        }

        let jar_verdict = jar_entry_compatibility(&entry, &target_loader, &target.game_version);
        let current_compatible = match &current_catalog {
            Some(version) => Some(catalog_version_matches(
                version,
                &target_loader,
                &target.game_version,
            )),
            None => jar_verdict,
        };
        let from_version = current_catalog
            .as_ref()
            .map(|version| {
                if version.version_number.trim().is_empty() {
                    version.name.clone()
                } else {
                    version.version_number.clone()
                }
            })
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                let version = entry.version.trim();
                if version.is_empty() || version == "—" {
                    None
                } else {
                    Some(version.to_string())
                }
            });
        let should_copy = match current_compatible {
            Some(true) => true,
            Some(false) => false,
            None => candidates.is_empty(),
        };

        let copy_catalog_source = if hash_version.is_some() {
            Some("modrinth")
        } else {
            source_record.map(|record| record.source.as_str())
        };

        if should_copy {
            let placed = match mods::place_mod_file(
                &source_path,
                source_sha1.as_deref(),
                &target_dir,
                file_name,
                overwrite,
            ) {
                Ok(PlaceOutcome::Installed { overwrote }) => {
                    record_copied_content(
                        state,
                        target,
                        file_name,
                        source_sha1.as_deref(),
                        source_record,
                        hash_version.as_ref(),
                    )?;
                    if overwrote {
                        result.overwritten.push(file_name.clone());
                    } else {
                        result.copied.push(file_name.clone());
                    }
                    true
                }
                Ok(PlaceOutcome::Unchanged) => {
                    record_copied_content(
                        state,
                        target,
                        file_name,
                        source_sha1.as_deref(),
                        source_record,
                        hash_version.as_ref(),
                    )?;
                    result.unchanged.push(file_name.clone());
                    true
                }
                Ok(PlaceOutcome::Conflict) => {
                    result.conflicts.push(file_name.clone());
                    false
                }
                Err(error) => {
                    result
                        .failed
                        .push(format!("{file_name}: {}", error.message));
                    false
                }
            };
            if placed {
                dependency_roots
                    .extend(local_dependency_requests(&entry.title, &entry.dependencies));
                if let (Some(catalog), Some(catalog_source)) =
                    (current_catalog.as_ref(), copy_catalog_source)
                {
                    dependency_roots.extend(catalog_dependency_requests(
                        &entry.title,
                        catalog_source,
                        &catalog.dependencies,
                    ));
                }
                finish_moved_source(state, source, paths, file_name, delete_source, &mut result);
            }
            continue;
        }

        if candidates.is_empty() {
            let detail = entry
                .minecraft_requirement
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|value| format!("Minecraft {value}"))
                .or_else(|| {
                    if entry.loaders.is_empty() {
                        None
                    } else {
                        Some(entry.loaders.join(", "))
                    }
                });
            result.unavailable.push(ModMigrationIssue {
                source_file: file_name.clone(),
                title: entry.title.clone(),
                reason: "not_in_catalog".into(),
                detail,
                project_url: None,
            });
            continue;
        }

        let mut replacement: Option<ResolvedReplacement> = None;
        let mut failures: Vec<ResolveFailure> = Vec::new();
        for (source_kind, project_id) in &candidates {
            match resolve_candidate(
                &http,
                &settings,
                source_kind,
                project_id,
                None,
                &target_loader,
                &target.game_version,
            )
            .await
            {
                Ok(Some(item)) => {
                    replacement = Some(item);
                    break;
                }
                Ok(None) => failures.push(ResolveFailure::new(
                    "no_compatible_version",
                    Some(format!("{source_kind}: {project_id}")),
                )),
                Err(failure) => failures.push(failure),
            }
        }
        let Some(replacement) = replacement else {
            let failure = select_failure(failures);
            result.unavailable.push(ModMigrationIssue {
                source_file: file_name.clone(),
                title: entry.title.clone(),
                reason: failure.reason,
                detail: failure.detail,
                project_url: failure.project_url,
            });
            continue;
        };

        let Some(desired_name) = desired_mod_file_name(&replacement.file_name, disabled) else {
            result.failed.push(format!(
                "{file_name}: некорректное имя файла {}",
                replacement.file_name
            ));
            continue;
        };
        let catalog_file_name = if disabled {
            desired_name.trim_end_matches(".disabled").to_string()
        } else {
            desired_name.clone()
        };
        let expected_sha1 = replacement.sha1.as_deref().filter(|value| !value.is_empty());
        match precheck_download_target(&target_dir, &desired_name, expected_sha1, overwrite) {
            Precheck::Conflict => {
                result.conflicts.push(file_name.clone());
                continue;
            }
            Precheck::Unchanged => {
                record_replacement_content(
                    state,
                    target,
                    &desired_name,
                    &replacement,
                    expected_sha1,
                )?;
                result.unchanged.push(file_name.clone());
                dependency_roots.extend(local_dependency_requests(&entry.title, &entry.dependencies));
                dependency_roots.extend(catalog_dependency_requests(
                    &entry.title,
                    &replacement.source,
                    &replacement.dependencies,
                ));
                finish_moved_source(state, source, paths, file_name, delete_source, &mut result);
                continue;
            }
            Precheck::Proceed => {}
        }

        let temp_path = target_dir.join(format!(".lunex-migrate-{}.tmp", uuid::Uuid::new_v4()));
        let mut download = DownloadFile::new(replacement.download_url.clone(), temp_path.clone());
        download.sha1 = expected_sha1.map(str::to_string);
        download.size = Some(replacement.size);
        download.label = Some(catalog_file_name.clone());
        if let Err(error) = download_many(
            app,
            &http,
            &state.downloads,
            vec![download],
            settings.download_threads as usize,
            settings.speed_limit_kbps,
            &format!("Миграция {}", entry.title),
        )
        .await
        {
            let _ = std::fs::remove_file(&temp_path);
            result
                .failed
                .push(format!("{file_name}: {}", error.message));
            continue;
        }
        let actual_sha1 = sha1_file(&temp_path)
            .ok()
            .or_else(|| expected_sha1.map(str::to_string));
        let placement = mods::place_mod_file(
            &temp_path,
            actual_sha1.as_deref(),
            &target_dir,
            &desired_name,
            overwrite,
        );
        let _ = std::fs::remove_file(&temp_path);
        match placement {
            Ok(PlaceOutcome::Installed { overwrote }) => {
                record_replacement_content(
                    state,
                    target,
                    &desired_name,
                    &replacement,
                    actual_sha1.as_deref(),
                )?;
                result.replaced.push(ModMigrationReplacement {
                    source_file: file_name.clone(),
                    file_name: desired_name,
                    title: entry.title.clone(),
                    from_version,
                    to_version: Some(replacement.version_number.clone()),
                    source: Some(replacement.source.clone()),
                    overwrote_existing: overwrote,
                });
                dependency_roots.extend(local_dependency_requests(&entry.title, &entry.dependencies));
                dependency_roots.extend(catalog_dependency_requests(
                    &entry.title,
                    &replacement.source,
                    &replacement.dependencies,
                ));
                finish_moved_source(state, source, paths, file_name, delete_source, &mut result);
            }
            Ok(PlaceOutcome::Unchanged) => {
                record_replacement_content(
                    state,
                    target,
                    &desired_name,
                    &replacement,
                    actual_sha1.as_deref(),
                )?;
                result.unchanged.push(file_name.clone());
                dependency_roots.extend(local_dependency_requests(&entry.title, &entry.dependencies));
                dependency_roots.extend(catalog_dependency_requests(
                    &entry.title,
                    &replacement.source,
                    &replacement.dependencies,
                ));
                finish_moved_source(state, source, paths, file_name, delete_source, &mut result);
            }
            Ok(PlaceOutcome::Conflict) => result.conflicts.push(file_name.clone()),
            Err(error) => result
                .failed
                .push(format!("{file_name}: {}", error.message)),
        }
    }

    if install_dependencies && !dependency_roots.is_empty() {
        install_migration_dependencies(
            app,
            state,
            target,
            paths,
            &target_dir,
            &settings,
            &http,
            &target_loader,
            overwrite,
            dependency_roots,
            &mut result,
        )
        .await?;
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFile;
    use crate::instances::{InstanceSettings, LoaderInfo};

    fn test_instance(id: &str, game_version: &str, loader: &str) -> Instance {
        Instance {
            id: id.to_string(),
            name: id.to_string(),
            icon: None,
            game_version: game_version.to_string(),
            loader: LoaderInfo {
                kind: loader.to_string(),
                version: "1".into(),
            },
            version_id: format!("{game_version}-{loader}"),
            group: None,
            created_at: 0,
            last_played: None,
            play_time_secs: 0,
            settings: InstanceSettings::default(),
        }
    }

    fn version(
        id: &str,
        game_versions: &[&str],
        loaders: &[&str],
        date: &str,
    ) -> ProjectVersion {
        ProjectVersion {
            id: id.to_string(),
            project_id: "project".into(),
            name: format!("Version {id}"),
            version_number: id.to_string(),
            changelog: None,
            game_versions: game_versions.iter().map(|value| value.to_string()).collect(),
            loaders: loaders.iter().map(|value| value.to_string()).collect(),
            date_published: Some(date.to_string()),
            downloads: 0,
            version_type: None,
            files: vec![ContentFile {
                url: Some(format!("https://example.invalid/{id}.jar")),
                filename: format!("mod-{id}.jar"),
                size: 10,
                primary: true,
                sha1: Some("abc".into()),
                sha512: None,
            }],
            dependencies: Vec::new(),
        }
    }

    fn entry(loaders: &[&str], requirement: Option<&str>) -> ModEntry {
        ModEntry {
            file_name: "mod.jar".into(),
            title: "Mod".into(),
            version: "1.0.0".into(),
            mod_id: Some("mod".into()),
            enabled: true,
            size: 10,
            sha1: None,
            icon: None,
            source: None,
            project_id: None,
            installed_version_id: None,
            loaders: loaders.iter().map(|value| value.to_string()).collect(),
            minecraft_requirement: requirement.map(str::to_string),
            dependencies: Vec::new(),
        }
    }

    #[test]
    fn loader_compatibility_handles_quilt_and_mismatch() {
        assert!(mod_loaders_compatible(&["fabric".into()], "fabric"));
        assert!(mod_loaders_compatible(&["fabric".into()], "quilt"));
        assert!(!mod_loaders_compatible(&["fabric".into()], "forge"));
        assert!(!mod_loaders_compatible(&["quilt".into()], "fabric"));
        assert!(mod_loaders_compatible(&[], "fabric"));
        assert!(mod_loaders_compatible(&["forge".into()], "vanilla"));
    }

    #[test]
    fn picks_latest_compatible_version_for_target() {
        let versions = vec![
            version("1.20-old", &["1.20.1"], &["fabric"], "2024-02-01T00:00:00Z"),
            version("1.21-fabric", &["1.21.1"], &["fabric"], "2024-03-01T00:00:00Z"),
            version("1.21-forge", &["1.21.1"], &["forge"], "2024-06-01T00:00:00Z"),
            version("1.21-old", &["1.21.1"], &["fabric"], "2024-01-01T00:00:00Z"),
        ];
        let picked = pick_compatible_version(versions.clone(), "fabric", "1.21.1")
            .expect("compatible fabric version");
        assert_eq!(picked.id, "1.21-fabric");

        let quilt = pick_compatible_version(versions.clone(), "quilt", "1.21.1")
            .expect("quilt accepts fabric");
        assert_eq!(quilt.id, "1.21-fabric");

        let forge = pick_compatible_version(versions.clone(), "forge", "1.21.1")
            .expect("forge version");
        assert_eq!(forge.id, "1.21-forge");

        let old = pick_compatible_version(versions.clone(), "fabric", "1.20.1")
            .expect("older game version");
        assert_eq!(old.id, "1.20-old");

        assert!(pick_compatible_version(versions, "fabric", "1.19.2").is_none());
    }

    #[test]
    fn jar_metadata_compatibility_detects_mismatches() {
        assert_eq!(
            jar_entry_compatibility(&entry(&["fabric"], None), "fabric", "1.21.1"),
            Some(true)
        );
        assert_eq!(
            jar_entry_compatibility(&entry(&["forge"], None), "fabric", "1.21.1"),
            Some(false)
        );
        assert_eq!(
            jar_entry_compatibility(&entry(&["fabric"], Some("[1.20.1,1.20.4]")), "fabric", "1.21.1"),
            Some(false)
        );
        assert_eq!(
            jar_entry_compatibility(&entry(&[], None), "fabric", "1.21.1"),
            None
        );
    }

    #[test]
    fn sanitizes_catalog_file_names() {
        assert_eq!(sanitize_mod_file_name("sodium-0.6.jar"), Some("sodium-0.6.jar".into()));
        assert_eq!(
            sanitize_mod_file_name("sodium-0.6-fabric.jar "),
            Some("sodium-0.6-fabric.jar".into())
        );
        assert_eq!(sanitize_mod_file_name("../escape.jar"), None);
        assert_eq!(sanitize_mod_file_name("dir/mod.jar"), None);
        assert_eq!(sanitize_mod_file_name("mod.zip"), None);
        assert_eq!(sanitize_mod_file_name(".hidden.jar"), None);
        assert_eq!(sanitize_mod_file_name(""), None);
        assert_eq!(
            desired_mod_file_name("sodium-0.6.jar", false),
            Some("sodium-0.6.jar".into())
        );
        assert_eq!(
            desired_mod_file_name("sodium-0.6.jar", true),
            Some("sodium-0.6.jar.disabled".into())
        );
        assert_eq!(desired_mod_file_name("../escape.jar", true), None);
    }

    #[test]
    fn selects_most_actionable_resolution_failure() {
        let failure = select_failure(vec![
            ResolveFailure::new("no_compatible_version", None),
            ResolveFailure::new("lookup_failed", Some("network".into())),
            ResolveFailure {
                reason: "manual_download".into(),
                detail: Some("manual".into()),
                project_url: Some("https://example.invalid".into()),
            },
            ResolveFailure::new("curseforge_key_missing", None),
        ]);
        assert_eq!(failure.reason, "manual_download");

        let failure = select_failure(vec![
            ResolveFailure::new("no_compatible_version", None),
            ResolveFailure::new("curseforge_key_missing", None),
        ]);
        assert_eq!(failure.reason, "curseforge_key_missing");

        let failure = select_failure(vec![ResolveFailure::new("no_compatible_version", None)]);
        assert_eq!(failure.reason, "no_compatible_version");
    }

    #[test]
    fn precheck_handles_conflicts_and_existing_toggle_state() {
        let root = std::env::temp_dir().join(format!(
            "lunex-mod-precheck-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let expected = crate::download::sha1_bytes(b"new-content");
        std::fs::write(root.join("mod.jar"), b"new-content").unwrap();
        std::fs::write(root.join("other.jar"), b"old-content").unwrap();
        std::fs::write(root.join("toggle.jar.disabled"), b"new-content").unwrap();
        std::fs::write(root.join("blocked.jar.disabled"), b"old-content").unwrap();

        assert_eq!(
            precheck_download_target(&root, "mod.jar", Some(&expected), false),
            Precheck::Unchanged
        );
        assert_eq!(
            precheck_download_target(&root, "other.jar", Some(&expected), false),
            Precheck::Conflict
        );
        assert_eq!(
            precheck_download_target(&root, "other.jar", Some(&expected), true),
            Precheck::Proceed
        );
        assert_eq!(
            precheck_download_target(&root, "toggle.jar", Some(&expected), false),
            Precheck::Proceed
        );
        assert_eq!(
            precheck_download_target(&root, "blocked.jar", Some(&expected), false),
            Precheck::Conflict
        );
        assert_eq!(
            precheck_download_target(&root, "freemod.jar", Some(&expected), false),
            Precheck::Proceed
        );
        assert_eq!(
            precheck_download_target(&root, "other.jar", None, false),
            Precheck::Proceed
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_target_instances_validation_helpers() {
        let fabric = test_instance("a", "1.21.1", "fabric");
        let forge = test_instance("b", "1.21.1", "forge");
        assert!(mods::validate_migration_instances(&fabric, &fabric).is_err());
        assert!(mods::validate_migration_instances(&fabric, &forge).is_err());
        assert!(mods::validate_migration_instances(&fabric, &test_instance("c", "1.20.1", "fabric")).is_ok());
    }

    #[test]
    fn builds_catalog_and_local_dependency_requests() {
        let deps = vec![
            Dependency {
                project_id: Some("proj".into()),
                version_id: Some("ver".into()),
                kind: "required".into(),
                name: Some("Fabric API".into()),
            },
            Dependency {
                project_id: Some("opt".into()),
                version_id: None,
                kind: "optional".into(),
                name: None,
            },
            Dependency {
                project_id: None,
                version_id: None,
                kind: "required".into(),
                name: None,
            },
        ];
        let requests = catalog_dependency_requests("Sodium", "modrinth", &deps);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].parent, "Sodium");
        assert_eq!(requests[0].project_id.as_deref(), Some("proj"));
        assert_eq!(requests[0].version_id.as_deref(), Some("ver"));
        assert_eq!(requests[0].source.as_deref(), Some("modrinth"));
        assert_eq!(requests[0].name.as_deref(), Some("Fabric API"));

        let local = local_dependency_requests(
            "Sodium",
            &[" fabric-api ".into(), "".into(), "sodium".into()],
        );
        assert_eq!(local.len(), 2);
        assert_eq!(local[0].parent, "Sodium");
        assert_eq!(local[0].mod_id.as_deref(), Some("fabric-api"));
        assert!(local[0].project_id.is_none());
        assert!(bundled_dependency("fabricloader"));
        assert!(bundled_dependency("minecraft"));
        assert!(bundled_dependency("fabric-loader"));
        assert!(!bundled_dependency("fabric-api"));
    }

    #[test]
    fn move_cleanup_deletes_source_only_when_enabled_and_succeeds() {
        use crate::download::DownloadManager;
        use crate::minecraft::launch::GameManager;
        use crate::state::settings::Settings;
        use parking_lot::{Mutex, RwLock};

        let root = std::env::temp_dir().join(format!(
            "lunex-migrate-move-{}",
            uuid::Uuid::new_v4()
        ));
        let paths = Paths::new(root);
        paths.ensure().unwrap();
        let source = test_instance("source", "1.21.1", "fabric");
        let dir = mods_dir(&source, &paths);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.jar"), b"mod").unwrap();
        let connection = db::open(&paths.db_file()).unwrap();
        db::record_content(
            &connection,
            &InstalledContent {
                instance_id: source.id.clone(),
                source: "modrinth".into(),
                project_id: "project".into(),
                version_id: "version".into(),
                kind: "mod".into(),
                file_name: "mod.jar".into(),
                sha1: Some(crate::download::sha1_bytes(b"mod")),
                download_url: None,
                title: "Mod".into(),
                installed_at: 1,
            },
        )
        .unwrap();
        let state = AppState {
            http: RwLock::new(reqwest::Client::new()),
            db: Mutex::new(connection),
            settings: RwLock::new(Settings::default()),
            paths: RwLock::new(paths.clone()),
            downloads: DownloadManager::new(),
            game: GameManager::default(),
        };

        let mut result = ModMigrationResult::default();
        finish_moved_source(&state, &source, &paths, "mod.jar", false, &mut result);
        assert!(dir.join("mod.jar").is_file());
        assert!(result.moved.is_empty());

        finish_moved_source(&state, &source, &paths, "mod.jar", true, &mut result);
        assert!(!dir.join("mod.jar").exists());
        assert_eq!(result.moved, vec!["mod.jar".to_string()]);
        let records = {
            let connection = state.db.lock();
            db::list_content(&connection, &source.id).unwrap()
        };
        assert!(records.is_empty());

        let _ = std::fs::remove_dir_all(&paths.root);
    }
}
