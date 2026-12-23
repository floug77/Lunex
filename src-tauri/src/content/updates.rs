
use crate::content::{curseforge, modrinth, provider};
use crate::download::{download_many, DownloadFile};
use crate::error::{AppError, Result};
use crate::instances::{mods, Instance};
use crate::state::paths::Paths;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::AppHandle;

const PREFS_PREFIX: &str = "mod_update_prefs:";
const HISTORY_PREFIX: &str = "mod_update_history:";
const HISTORY_LIMIT: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdate {
    pub file_name: String,
    pub title: String,
    pub current_version: String,
    pub new_version: String,
    pub source: String,
    pub project_id: String,
    pub version_id: String,
    pub download_url: Option<String>,
    pub new_file_name: String,
    pub sha1: Option<String>,
    pub manual: bool,
    pub project_url: Option<String>,
    #[serde(default)]
    pub version_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub updates: Vec<ModUpdate>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdatePref {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub pinned_version: Option<String>,
    #[serde(default)]
    pub ignored_version_id: Option<String>,
    #[serde(default)]
    pub ignored_version: Option<String>,
    #[serde(default)]
    pub channel: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdateHistoryEntry {
    pub id: String,
    pub checked_at: i64,
    pub updates_found: usize,
    pub updated: usize,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdateState {
    pub prefs: Vec<ModUpdatePref>,
    pub history: Vec<ModUpdateHistoryEntry>,
}

fn pref_key(project_id: &str, file_name: &str) -> String {
    let project = project_id.trim();
    if !project.is_empty() {
        project.to_string()
    } else {
        file_name.trim().to_string()
    }
}

fn normalize_channel_value(channel: Option<&str>) -> String {
    match channel.unwrap_or("release").trim().to_ascii_lowercase().as_str() {
        "beta" => "beta".to_string(),
        "alpha" => "alpha".to_string(),
        _ => "release".to_string(),
    }
}

fn normalize_pref(mut pref: ModUpdatePref) -> ModUpdatePref {
    pref.project_id = pref.project_id.trim().to_string();
    pref.file_name = pref.file_name.trim().to_string();
    pref.title = pref.title.trim().to_string();
    pref.key = pref_key(&pref.project_id, &pref.file_name);
    pref.pinned_version = pref
        .pinned_version
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    pref.ignored_version_id = pref
        .ignored_version_id
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    pref.ignored_version = pref
        .ignored_version
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    pref.channel = Some(normalize_channel_value(pref.channel.as_deref()));
    pref
}

fn pref_is_active(pref: &ModUpdatePref) -> bool {
    pref.pinned_version.is_some()
        || pref.ignored_version_id.is_some()
        || pref.ignored_version.is_some()
        || pref.channel.as_deref().unwrap_or("release") != "release"
}

fn read_prefs(state: &AppState, instance_id: &str) -> Vec<ModUpdatePref> {
    let connection = state.db.lock();
    crate::state::db::get_meta(&connection, &format!("{PREFS_PREFIX}{instance_id}"))
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<Vec<ModUpdatePref>>(&raw).ok())
        .unwrap_or_default()
}

fn write_prefs(state: &AppState, instance_id: &str, prefs: &[ModUpdatePref]) -> Result<()> {
    let connection = state.db.lock();
    crate::state::db::set_meta(
        &connection,
        &format!("{PREFS_PREFIX}{instance_id}"),
        &serde_json::to_string(prefs)?,
    )
}

pub fn list_prefs(state: &AppState, instance_id: &str) -> Vec<ModUpdatePref> {
    read_prefs(state, instance_id)
}

pub fn set_update_pref(
    state: &AppState,
    instance_id: &str,
    pref: ModUpdatePref,
) -> Result<Vec<ModUpdatePref>> {
    let pref = normalize_pref(pref);
    if pref.key.is_empty() {
        return Err(AppError::new("mod_pref", "Не указан мод для настройки обновлений"));
    }
    let mut prefs = read_prefs(state, instance_id);
    prefs.retain(|item| item.key != pref.key);
    if pref_is_active(&pref) {
        prefs.push(pref);
    }
    write_prefs(state, instance_id, &prefs)?;
    Ok(prefs)
}

fn read_history(state: &AppState, instance_id: &str) -> Vec<ModUpdateHistoryEntry> {
    let connection = state.db.lock();
    crate::state::db::get_meta(&connection, &format!("{HISTORY_PREFIX}{instance_id}"))
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<Vec<ModUpdateHistoryEntry>>(&raw).ok())
        .unwrap_or_default()
}

pub fn record_history(
    state: &AppState,
    instance_id: &str,
    updates_found: usize,
    updated: usize,
    kind: &str,
) -> Result<()> {
    let mut history = read_history(state, instance_id);
    history.insert(
        0,
        ModUpdateHistoryEntry {
            id: uuid::Uuid::new_v4().simple().to_string(),
            checked_at: chrono::Utc::now().timestamp(),
            updates_found,
            updated,
            kind: kind.to_string(),
        },
    );
    history.truncate(HISTORY_LIMIT);
    let connection = state.db.lock();
    crate::state::db::set_meta(
        &connection,
        &format!("{HISTORY_PREFIX}{instance_id}"),
        &serde_json::to_string(&history)?,
    )
}

pub fn get_update_state(state: &AppState, instance_id: &str) -> ModUpdateState {
    ModUpdateState {
        prefs: read_prefs(state, instance_id),
        history: read_history(state, instance_id),
    }
}

fn allowed_channels(channel: &str) -> &'static [&'static str] {
    match channel {
        "alpha" => &["release", "beta", "alpha"],
        "beta" => &["release", "beta"],
        _ => &["release"],
    }
}

fn version_type_allowed(version_type: Option<&str>, channel: &str) -> bool {
    let kind = version_type.unwrap_or("release").to_ascii_lowercase();
    allowed_channels(channel)
        .iter()
        .any(|allowed| *allowed == kind)
}

fn find_pref<'a>(
    prefs: &'a [ModUpdatePref],
    project_id: &str,
    file_name: &str,
) -> Option<&'a ModUpdatePref> {
    let project = project_id.trim();
    prefs.iter().find(|pref| {
        (!project.is_empty() && pref.project_id == project)
            || pref.key == project && !project.is_empty()
            || (!file_name.trim().is_empty()
                && (pref.file_name == file_name || pref.key == file_name))
    })
}

fn is_ignored(pref: Option<&ModUpdatePref>, version_id: &str, version: &str) -> bool {
    let Some(pref) = pref else {
        return false;
    };
    let id_match = pref
        .ignored_version_id
        .as_deref()
        .map(|value| !value.is_empty() && value == version_id)
        .unwrap_or(false);
    let version_match = pref
        .ignored_version
        .as_deref()
        .map(|value| !value.is_empty() && value == version)
        .unwrap_or(false);
    id_match || version_match
}

pub async fn check_updates(
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
) -> Result<UpdateCheckResult> {
    let settings = state.settings();
    let http = state.client();
    let entries = mods::list_mods(instance, paths)?;
    let installed = {
        let connection = state.db.lock();
        crate::state::db::list_content(&connection, &instance.id)?
    };
    let prefs = read_prefs(state, &instance.id);
    let mut updates = Vec::new();
    let mut warnings = Vec::new();

    let hashes: Vec<String> = entries
        .iter()
        .filter(|entry| entry.enabled)
        .filter_map(|entry| entry.sha1.clone())
        .collect();
    let mut installed_versions: HashMap<String, serde_json::Value> = HashMap::new();
    let mut latest_versions: HashMap<String, serde_json::Value> = HashMap::new();

    if !hashes.is_empty() {
        if let Ok(value) = modrinth::versions_by_hashes(
            &http,
            &settings.modrinth_user_agent,
            &hashes,
        )
        .await
        {
            if let Some(map) = value.as_object() {
                for (hash, version) in map {
                    installed_versions.insert(hash.clone(), version.clone());
                }
            }
        }
        let loader = if instance.loader.is_vanilla() {
            None
        } else {
            Some(instance.loader.kind.as_str())
        };
        match modrinth::latest_by_hashes(
            &http,
            &settings.modrinth_user_agent,
            &hashes,
            &instance.game_version,
            loader,
        )
        .await
        {
            Ok(value) => {
                if let Some(map) = value.as_object() {
                    for (hash, version) in map {
                        latest_versions.insert(hash.clone(), version.clone());
                    }
                }
            }
            Err(error) => warnings.push(error.message),
        }
    }

    let loader = if instance.loader.is_vanilla() {
        None
    } else {
        Some(instance.loader.kind.as_str())
    };

    for entry in &entries {
        if !entry.enabled {
            continue;
        }
        let Some(hash) = &entry.sha1 else {
            continue;
        };
        let installed_version = installed_versions
            .get(hash)
            .cloned()
            .or_else(|| {
                installed
                    .iter()
                    .find(|item| item.sha1.as_deref() == Some(hash.as_str()))
                    .map(|item| {
                        serde_json::json!({
                            "id": item.version_id,
                            "project_id": item.project_id,
                            "version_number": item.title,
                            "name": item.title,
                        })
                    })
            });
        let Some(installed_version) = installed_version else {
            continue;
        };
        let installed_id = installed_version["id"].as_str().unwrap_or_default();
        let initial_project_id = installed_version["project_id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let pref = find_pref(&prefs, &initial_project_id, &entry.file_name);
        if pref
            .and_then(|item| item.pinned_version.as_deref())
            .map(|value| !value.is_empty())
            .unwrap_or(false)
        {
            continue;
        }
        let channel = normalize_channel_value(pref.and_then(|item| item.channel.as_deref()));
        let latest_raw = latest_versions.get(hash);
        let need_query = channel != "release"
            || latest_raw
                .map(|value| !version_type_allowed(value["version_type"].as_str(), "release"))
                .unwrap_or(false);
        let mut candidate: Option<serde_json::Value> = None;
        if channel == "release" && !need_query {
            candidate = latest_raw.cloned();
        } else if need_query {
            if !initial_project_id.is_empty() {
                match modrinth::project_versions_raw(
                    &http,
                    &settings.modrinth_user_agent,
                    &initial_project_id,
                    &instance.game_version,
                    loader,
                )
                .await
                {
                    Ok(versions) => {
                        candidate = versions.into_iter().find(|version| {
                            version_type_allowed(version["version_type"].as_str(), &channel)
                        });
                    }
                    Err(error) => warnings.push(format!("{}: {}", entry.title, error.message)),
                }
            }
        } else if channel == "release" {
            // No offered update for the release channel.
            continue;
        }
        let Some(latest) = candidate else {
            continue;
        };
        let latest_id = latest["id"].as_str().unwrap_or_default();
        if latest_id.is_empty() || installed_id == latest_id {
            continue;
        }
        let new_version = latest["version_number"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        if is_ignored(pref, latest_id, &new_version) {
            continue;
        }
        let file = latest["files"].as_array().and_then(|files| {
            files
                .iter()
                .find(|file| file["primary"].as_bool() == Some(true))
                .or_else(|| files.first())
        });
        let Some(file) = file else {
            continue;
        };
        let project_id = latest["project_id"]
            .as_str()
            .filter(|value| !value.is_empty())
            .unwrap_or(&initial_project_id)
            .to_string();
        updates.push(ModUpdate {
            file_name: entry.file_name.clone(),
            title: entry.title.clone(),
            current_version: installed_version["version_number"]
                .as_str()
                .unwrap_or(&entry.version)
                .to_string(),
            new_version,
            source: "modrinth".into(),
            project_id,
            version_id: latest_id.to_string(),
            download_url: file["url"].as_str().map(|s| s.to_string()),
            new_file_name: file["filename"]
                .as_str()
                .unwrap_or(&entry.file_name)
                .to_string(),
            sha1: file["hashes"]["sha1"].as_str().map(|s| s.to_string()),
            manual: false,
            project_url: None,
            version_type: latest["version_type"]
                .as_str()
                .map(|value| value.to_lowercase()),
        });
    }

    let cf_key = settings.curseforge_api_key.trim();
    if !cf_key.is_empty() {
        for item in installed.iter().filter(|item| {
            item.source == "curseforge" && item.kind == "mod"
        }) {
            let entry = entries
                .iter()
                .find(|entry| entry.file_name == item.file_name);
            let Some(entry) = entry else {
                continue;
            };
            if !entry.enabled {
                continue;
            }
            let pref = find_pref(&prefs, &item.project_id, &entry.file_name);
            if pref
                .and_then(|value| value.pinned_version.as_deref())
                .map(|value| !value.is_empty())
                .unwrap_or(false)
            {
                continue;
            }
            let channel = normalize_channel_value(pref.and_then(|value| value.channel.as_deref()));
            let allowed = allowed_channels(&channel);
            match curseforge::latest_compatible_file_for_channel(
                &http,
                cf_key,
                &item.project_id,
                &instance.game_version,
                loader,
                allowed,
            )
            .await
            {
                Ok(Some(version)) => {
                    if version.id == item.version_id {
                        continue;
                    }
                    if is_ignored(pref, &version.id, &version.name) {
                        continue;
                    }
                    let file = version.primary_file().cloned();
                    let Some(file) = file else {
                        continue;
                    };
                    let manual = file.url.is_none();
                    let project_url = if manual {
                        provider(&http, &settings, "curseforge")
                            .ok()
                            .map(|p| p.project_url(&crate::content::ProjectSummary {
                                id: item.project_id.clone(),
                                source: "curseforge".into(),
                                slug: item.project_id.clone(),
                                name: item.title.clone(),
                                summary: String::new(),
                                icon_url: None,
                                author: String::new(),
                                downloads: 0,
                                followers: 0,
                                categories: Vec::new(),
                                project_type: "mod".into(),
                                updated: None,
                                game_versions: Vec::new(),
                                loaders: Vec::new(),
                            }))
                    } else {
                        None
                    };
                    updates.push(ModUpdate {
                        file_name: entry.file_name.clone(),
                        title: entry.title.clone(),
                        current_version: item.title.clone(),
                        new_version: version.name.clone(),
                        source: "curseforge".into(),
                        project_id: item.project_id.clone(),
                        version_id: version.id.clone(),
                        download_url: file.url.clone(),
                        new_file_name: file.filename.clone(),
                        sha1: file.sha1.clone(),
                        manual,
                        project_url,
                        version_type: version.version_type.clone(),
                    });
                }
                Ok(None) => {}
                Err(error) => warnings.push(error.message),
            }
        }
    } else if installed.iter().any(|item| item.source == "curseforge") {
        warnings.push("Для проверки обновлений CurseForge добавьте API-ключ в настройках".into());
    }

    Ok(UpdateCheckResult { updates, warnings })
}

pub async fn apply_update(
    app: &AppHandle,
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    update: &ModUpdate,
) -> Result<()> {
    if update.manual || update.download_url.is_none() {
        return Err(AppError::new(
            "manual_download",
            "Это обновление нужно скачать вручную с сайта автора",
        ));
    }
    crate::content::mod_backups::create_auto_backup(
        state,
        instance,
        paths,
        "before_update",
    )?;
    let settings = state.settings();
    let dir = crate::instances::mods_dir(instance, paths);
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(&update.new_file_name);
    let mut download = DownloadFile::new(
        update.download_url.clone().unwrap_or_default(),
        dest.clone(),
    );
    download.sha1 = update.sha1.clone();
    download.label = Some(update.new_file_name.clone());

    download_many(
        app,
        &state.client(),
        &state.downloads,
        vec![download],
        settings.download_threads as usize,
        settings.speed_limit_kbps,
        &format!("Обновление {}", update.title),
    )
    .await?;

    let old = dir.join(&update.file_name);
    if old.is_file() && old != dest {
        let _ = std::fs::remove_file(&old);
    }
    {
        let connection = state.db.lock();
        crate::state::db::remove_content(&connection, &instance.id, &update.file_name)?;
        crate::state::db::record_content(
            &connection,
            &crate::state::db::InstalledContent {
                instance_id: instance.id.clone(),
                source: update.source.clone(),
                project_id: update.project_id.clone(),
                version_id: update.version_id.clone(),
                kind: "mod".into(),
                file_name: update.new_file_name.clone(),
                sha1: update.sha1.clone().or_else(|| crate::download::sha1_file(&dest).ok()),
                download_url: update.download_url.clone(),
                title: update.new_version.clone(),
                installed_at: chrono::Utc::now().timestamp(),
            },
        )?;
    }
    Ok(())
}
