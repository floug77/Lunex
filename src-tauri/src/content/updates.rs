
use crate::content::{curseforge, modrinth, provider};
use crate::download::{download_many, DownloadFile};
use crate::error::{AppError, Result};
use crate::instances::{mods, Instance};
use crate::state::paths::Paths;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::AppHandle;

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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub updates: Vec<ModUpdate>,
    pub warnings: Vec<String>,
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

    for entry in &entries {
        if !entry.enabled {
            continue;
        }
        let Some(hash) = &entry.sha1 else {
            continue;
        };
        let Some(latest) = latest_versions.get(hash) else {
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
        let latest_id = latest["id"].as_str().unwrap_or_default();
        if installed_id == latest_id || latest_id.is_empty() {
            continue;
        }
        let file = latest["files"]
            .as_array()
            .and_then(|files| files.iter().find(|file| file["primary"].as_bool() == Some(true)).or_else(|| files.first()));
        let Some(file) = file else {
            continue;
        };
        updates.push(ModUpdate {
            file_name: entry.file_name.clone(),
            title: entry.title.clone(),
            current_version: installed_version["version_number"]
                .as_str()
                .unwrap_or(&entry.version)
                .to_string(),
            new_version: latest["version_number"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            source: "modrinth".into(),
            project_id: latest["project_id"].as_str().unwrap_or_default().to_string(),
            version_id: latest_id.to_string(),
            download_url: file["url"].as_str().map(|s| s.to_string()),
            new_file_name: file["filename"]
                .as_str()
                .unwrap_or(&entry.file_name)
                .to_string(),
            sha1: file["hashes"]["sha1"].as_str().map(|s| s.to_string()),
            manual: false,
            project_url: None,
        });
    }

    let cf_key = settings.curseforge_api_key.trim();
    if !cf_key.is_empty() {
        let loader = if instance.loader.is_vanilla() {
            None
        } else {
            Some(instance.loader.kind.as_str())
        };
        for item in installed.iter().filter(|item| {
            item.source == "curseforge" && item.kind == "mod"
        }) {
            let entry = entries
                .iter()
                .find(|entry| entry.file_name == item.file_name);
            let Some(entry) = entry else {
                continue;
            };
            match curseforge::latest_compatible_file(
                &http,
                cf_key,
                &item.project_id,
                &instance.game_version,
                loader,
            )
            .await
            {
                Ok(Some(version)) => {
                    if version.id == item.version_id {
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
