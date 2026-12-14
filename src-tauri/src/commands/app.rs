
use crate::auth;
use crate::error::{AppError, Result};
use crate::instances;
use crate::state::db;
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use crate::state::AppState;
use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub os: String,
    pub arch: String,
    pub total_memory_mb: u64,
    pub version: String,
    pub data_dir: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub settings: Settings,
    pub accounts: Vec<db::AccountRecord>,
    pub instances: Vec<instances::Instance>,
    pub groups: Vec<String>,
    pub active_account: Option<String>,
    pub system: SystemInfo,
}

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Result<Bootstrap> {
    let settings = state.settings();
    let accounts = {
        let connection = state.db.lock();
        db::list_accounts(&connection)?
    };
    let paths = state.paths();
    let instances = instances::list_instances(&paths)?;
    let groups = instances::list_groups(&paths);
    let total_memory_mb = {
        use sysinfo::System;
        let mut system = System::new();
        system.refresh_memory();
        system.total_memory() / 1024 / 1024
    };
    Ok(Bootstrap {
        active_account: settings.active_account.clone(),
        settings,
        accounts,
        instances,
        groups,
        system: SystemInfo {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            total_memory_mb,
            version: env!("CARGO_PKG_VERSION").to_string(),
            data_dir: paths.root.to_string_lossy().to_string(),
        },
    })
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings> {
    Ok(state.settings())
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<Settings> {
    let previous = state.settings();
    state.apply_settings(settings)?;
    let saved = state.settings();
    crate::media::set_enabled(saved.music_integration);
    if previous.lunex_skins != saved.lunex_skins {
        sync_lunex_skins(&state, saved.lunex_skins);
    }
    let _ = app.emit("settings:changed", &saved);
    Ok(saved)
}

/// Publishes or removes all offline skins in the background when the user
/// toggles Lunex Skins sharing. Errors are logged and never block settings.
fn sync_lunex_skins(state: &AppState, enabled: bool) {
    let settings = state.settings();
    let paths = state.paths();
    let client = state.client();
    let accounts = {
        let connection = state.db.lock();
        crate::state::db::list_accounts(&connection)
            .unwrap_or_default()
            .into_iter()
            .filter(|account| account.kind == "offline")
            .collect::<Vec<_>>()
    };
    if accounts.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let Some(url) = crate::skins_service::resolve(&client, &settings).await else {
            return;
        };
        for account in accounts {
            let session = crate::lunex_account::load_session(&paths, &account.id);
            let result = if enabled {
                let skin_file = crate::commands::auth::local_skin_file(&paths, &account.id);
                crate::skins_service::ensure_published(
                    &client,
                    &paths,
                    &url,
                    &account.username,
                    &account.skin_model,
                    &skin_file,
                    session.as_deref(),
                )
                .await
                .map(|_| ())
            } else {
                crate::skins_service::unpublish_offline_auto(
                    &client,
                    &paths,
                    &url,
                    &account.username,
                    session.as_deref(),
                )
                .await
            };
            if let Err(error) = result {
                tracing::warn!("Lunex Skins: {}", error.log_line());
            }
        }
    });
}

#[tauri::command]
pub fn get_system_info(state: State<'_, AppState>) -> Result<SystemInfo> {
    use sysinfo::System;
    let mut system = System::new();
    system.refresh_memory();
    Ok(SystemInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        total_memory_mb: system.total_memory() / 1024 / 1024,
        version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: state.paths().root.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub async fn set_data_dir(
    app: AppHandle,
    state: State<'_, AppState>,
    new_dir: Option<String>,
    move_data: bool,
) -> Result<Settings> {
    let current = state.paths();
    let target = match new_dir.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => Paths::default_data_dir()?,
    };
    if target == current.root {
        return Ok(state.settings());
    }
    if target.starts_with(&current.root) {
        return Err(AppError::new(
            "data_dir",
            "Новая папка не может находиться внутри текущей папки данных",
        ));
    }

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "data-move",
            "title": "Перенос данных",
            "message": if move_data { "Копирование файлов..." } else { "Создание папки..." },
            "progress": 0.1
        }),
    );

    if move_data {
        let source = current.root.clone();
        let destination = target.clone();
        tokio::task::spawn_blocking(move || {
            copy_dir_all(&source, &destination)
        })
        .await??;
    }

    state.relocate(target.clone())?;
    let mut settings = state.settings();
    settings.data_dir = Some(target.to_string_lossy().to_string());
    state.apply_settings(settings.clone())?;
    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "data-move",
            "title": "Перенос данных",
            "message": "Готово",
            "progress": 1.0
        }),
    );
    Ok(settings)
}

fn copy_dir_all(source: &std::path::Path, target: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            copy_dir_all(&path, &destination)?;
        } else if !destination.exists() {
            std::fs::copy(&path, &destination).map_err(|e| {
                AppError::io(format!("Не удалось скопировать {}", path.display()), e)
            })?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn open_path(path: String) -> Result<()> {
    let path = PathBuf::from(path);
    if path.is_file() {
        tauri_plugin_opener::open_path(path.to_string_lossy().to_string(), None::<&str>)
            .map_err(|e| AppError::msg(format!("Не удалось открыть файл: {e}")))?;
        return Ok(());
    }
    crate::state::paths::open_folder(&path)
}

#[tauri::command]
pub fn open_url(url: String) -> Result<()> {
    tauri_plugin_opener::open_url(url, None::<&str>)
        .map_err(|e| AppError::msg(format!("Не удалось открыть ссылку: {e}")))
}

#[tauri::command]
pub fn reveal_path(path: String) -> Result<()> {
    tauri_plugin_opener::reveal_item_in_dir(path)
        .map_err(|e| AppError::msg(format!("Не удалось показать файл: {e}")))
}

#[tauri::command]
pub fn read_image(path: String) -> Result<String> {
    crate::instances::misc::read_image_data_url(&PathBuf::from(path))
}

#[tauri::command]
pub fn read_text_file(path: String, max_lines: Option<usize>) -> Result<String> {
    crate::instances::misc::read_text_tail(&PathBuf::from(path), max_lines.unwrap_or(20_000))
}

#[tauri::command]
pub fn clear_cache(state: State<'_, AppState>) -> Result<u64> {
    let paths = state.paths();
    let mut removed = 0u64;
    for dir in [paths.downloads_cache(), paths.temp()] {
        if dir.exists() {
            removed += crate::instances::worlds::dir_size(&dir);
            let _ = std::fs::remove_dir_all(&dir);
        }
        let _ = std::fs::create_dir_all(&dir);
    }
    Ok(removed)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityReport {
    pub checked: usize,
    pub broken: Vec<String>,
}

#[tauri::command]
pub async fn check_integrity(
    state: State<'_, AppState>,
    instance_id: Option<String>,
) -> Result<IntegrityReport> {
    let paths = state.paths();
    let mut broken = Vec::new();
    let mut checked = 0usize;

    if let Some(instance_id) = instance_id {
        let instance = instances::load_instance(&paths, &instance_id)?;
        let mods = instances::mods::list_mods(&instance, &paths)?;
        let recorded = {
            let connection = state.db.lock();
            db::list_content(&connection, &instance_id)?
        };
        for item in &recorded {
            if item.kind != "mod" {
                continue;
            }
            let file = instances::mods_dir(&instance, &paths).join(&item.file_name);
            checked += 1;
            if !file.is_file() {
                broken.push(format!("{} — файл отсутствует", item.file_name));
                continue;
            }
            if let Some(expected) = &item.sha1 {
                match crate::download::sha1_file(&file) {
                    Ok(actual) if actual.eq_ignore_ascii_case(expected) => {}
                    Ok(_) => broken.push(format!("{} — повреждён", item.file_name)),
                    Err(error) => broken.push(format!("{} — {}", item.file_name, error.message)),
                }
            }
        }
        for entry in mods {
            checked += 1;
            if entry.size == 0 {
                broken.push(format!("{} — пустой файл", entry.file_name));
            }
        }

        let manifest = crate::minecraft::manifest::fetch_manifest(&state.client(), &paths)
            .await
            .ok();
        if let Ok(resolved) = crate::minecraft::manifest::resolve_version(
            &state.client(),
            &paths,
            &instance.version_id,
            manifest.as_ref(),
        )
        .await
        {
            for library in &resolved.libraries {
                if !crate::minecraft::manifest::library_allowed(library) {
                    continue;
                }
                let Ok(path) = crate::minecraft::manifest::maven_to_path(&library.name) else {
                    continue;
                };
                let file = paths.libraries().join(&path);
                checked += 1;
                if !file.is_file() {
                    broken.push(format!("libraries/{} — отсутствует", path.display()));
                }
            }
        }
    } else {
        let mods_dir = paths.root.join("instances");
        let _ = mods_dir;
    }

    Ok(IntegrityReport { checked, broken })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub version: Option<String>,
    pub current_version: Option<String>,
    pub notes: Option<String>,
    pub date: Option<String>,
    pub error: Option<String>,
}

const UPDATE_REPO: &str = "floug77/Lunex";

fn update_endpoint(channel: &str) -> String {
    if channel == "beta" {
        format!("https://github.com/{UPDATE_REPO}/releases/download/beta/latest.json")
    } else {
        format!("https://github.com/{UPDATE_REPO}/releases/latest/download/latest.json")
    }
}

fn build_updater(
    app: &AppHandle,
    state: &AppState,
) -> Result<tauri_plugin_updater::Updater> {
    use tauri_plugin_updater::UpdaterExt;

    let endpoint = update_endpoint(&state.settings().update_channel);
    let url = tauri::Url::parse(&endpoint)
        .map_err(|e| AppError::msg(format!("Некорректный адрес обновлений: {e}")))?;
    app.updater_builder()
        .endpoints(vec![url])
        .map_err(|e| AppError::msg(format!("Обновления недоступны: {e}")))?
        .build()
        .map_err(|e| AppError::msg(format!("Обновления недоступны: {e}")))
}

#[tauri::command]
pub async fn check_app_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateInfo> {
    let beta = state.settings().update_channel == "beta";
    let updater = match build_updater(&app, &state) {
        Ok(updater) => updater,
        Err(error) => {
            return Ok(UpdateInfo {
                available: false,
                version: None,
                current_version: Some(env!("CARGO_PKG_VERSION").into()),
                notes: None,
                date: None,
                error: Some(error.to_string()),
            })
        }
    };
    match updater.check().await {
        Ok(Some(update)) => {
            let prerelease = update.version.contains('-');
            if prerelease && !beta {
                return Ok(UpdateInfo {
                    available: false,
                    version: None,
                    current_version: Some(env!("CARGO_PKG_VERSION").into()),
                    notes: None,
                    date: None,
                    error: None,
                });
            }
            Ok(UpdateInfo {
                available: true,
                version: Some(update.version.clone()),
                current_version: Some(update.current_version.clone()),
                notes: update.body.clone(),
                date: update.date.map(|date| date.to_string()),
                error: None,
            })
        }
        Ok(None) => Ok(UpdateInfo {
            available: false,
            version: None,
            current_version: Some(env!("CARGO_PKG_VERSION").into()),
            notes: None,
            date: None,
            error: None,
        }),
        Err(error) => Ok(UpdateInfo {
            available: false,
            version: None,
            current_version: Some(env!("CARGO_PKG_VERSION").into()),
            notes: None,
            date: None,
            error: Some(error.to_string()),
        }),
    }
}

#[tauri::command]
pub async fn install_app_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<()> {
    let updater = build_updater(&app, &state)?;
    let update = updater
        .check()
        .await
        .map_err(|e| AppError::msg(format!("Не удалось проверить обновления: {e}")))?
        .ok_or_else(|| AppError::new("no_update", "Обновлений нет"))?;
    update
        .download_and_install(|_chunk, _total| {}, || {})
        .await
        .map_err(|e| AppError::msg(format!("Не удалось установить обновление: {e}")))?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRelease {
    pub version: String,
    pub tag: String,
    pub name: String,
    pub published_at: Option<String>,
    pub prerelease: bool,
}

/// Lists every published GitHub release that ships a Windows NSIS installer,
/// newest first, so the user can switch to any launcher version.
#[tauri::command]
pub async fn list_app_releases(state: State<'_, AppState>) -> Result<Vec<AppRelease>> {
    let response = state
        .client()
        .get(format!(
            "https://api.github.com/repos/{UPDATE_REPO}/releases?per_page=100"
        ))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Lunex")
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось получить список версий", e))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "releases",
            format!("GitHub: HTTP {}", response.status()),
        ));
    }
    let releases: Vec<serde_json::Value> = response
        .json()
        .await
        .map_err(|e| AppError::http("Не удалось прочитать список версий", e))?;

    let mut result = Vec::new();
    for release in releases {
        if release["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let tag = release["tag_name"].as_str().unwrap_or_default().to_string();
        let version = tag.trim_start_matches('v').to_string();
        if semver::Version::parse(&version).is_err() {
            continue;
        }
        let has_installer = release["assets"]
            .as_array()
            .map(|assets| {
                assets.iter().any(|asset| {
                    asset["name"]
                        .as_str()
                        .map(|name| name.ends_with("_x64-setup.exe"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if !has_installer {
            continue;
        }
        result.push(AppRelease {
            version: version.clone(),
            tag,
            name: release["name"].as_str().unwrap_or(&version).to_string(),
            published_at: release["published_at"].as_str().map(str::to_string),
            prerelease: release["prerelease"].as_bool().unwrap_or(false),
        });
    }

    result.sort_by(|a, b| {
        let left = semver::Version::parse(&a.version).ok();
        let right = semver::Version::parse(&b.version).ok();
        right.cmp(&left)
    });
    Ok(result)
}

/// Installs a specific published launcher version, including downgrades.
#[tauri::command]
pub async fn install_app_version(
    app: AppHandle,
    version: String,
) -> Result<()> {
    use tauri_plugin_updater::UpdaterExt;

    let parsed = semver::Version::parse(version.trim().trim_start_matches('v'))
        .map_err(|_| AppError::new("version", "Некорректная версия лаунчера"))?;
    if parsed == app.package_info().version {
        return Err(AppError::new(
            "same_version",
            "Эта версия уже установлена",
        ));
    }
    let endpoint = format!(
        "https://github.com/{UPDATE_REPO}/releases/download/v{parsed}/latest.json"
    );
    let url = tauri::Url::parse(&endpoint)
        .map_err(|e| AppError::msg(format!("Некорректный адрес версии: {e}")))?;
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| AppError::msg(format!("Версия недоступна: {e}")))?
        .version_comparator(|_, _| true)
        .build()
        .map_err(|e| AppError::msg(format!("Версия недоступна: {e}")))?;
    let update = updater
        .check()
        .await
        .map_err(|e| AppError::msg(format!("Не удалось проверить версию: {e}")))?
        .ok_or_else(|| AppError::new("no_version", "Версия не найдена"))?;
    if update.version != parsed.to_string() {
        return Err(AppError::new(
            "version_mismatch",
            "Сервер вернул другую версию",
        ));
    }
    update
        .download_and_install(|_chunk, _total| {}, || {})
        .await
        .map_err(|e| AppError::msg(format!("Не удалось установить версию: {e}")))?;
    Ok(())
}

#[tauri::command]
pub fn save_text_file(destination: String, content: String) -> Result<String> {
    let destination = PathBuf::from(destination);
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&destination, content)?;
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
pub fn save_data_url(destination: String, data_url: String) -> Result<String> {
    use base64::Engine;
    let payload = data_url
        .split_once(',')
        .map(|(_, value)| value)
        .unwrap_or(data_url.as_str());
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|e| AppError::msg(format!("Некорректные данные изображения: {e}")))?;
    let destination = PathBuf::from(destination);
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&destination, bytes)?;
    Ok(destination.to_string_lossy().to_string())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub path: String,
    pub bytes: u64,
}

#[tauri::command]
pub async fn export_launcher_backup(
    state: State<'_, AppState>,
    destination: String,
) -> Result<BackupResult> {
    let paths = state.paths();
    let destination = PathBuf::from(destination);
    let target = destination.clone();
    let bytes = tokio::task::spawn_blocking(move || {
        crate::backup::export_backup(&paths, &target)
    })
    .await??;
    Ok(BackupResult {
        path: destination.to_string_lossy().to_string(),
        bytes,
    })
}

#[tauri::command]
pub async fn import_launcher_backup(
    state: State<'_, AppState>,
    source: String,
) -> Result<()> {
    let paths = state.paths();
    let source = PathBuf::from(source);
    tokio::task::spawn_blocking(move || crate::backup::import_backup(&paths, &source))
        .await??;
    Ok(())
}

#[tauri::command]
pub async fn export_diagnostics(
    state: State<'_, AppState>,
    destination: String,
) -> Result<String> {
    let paths = state.paths();
    let settings = state.settings();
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
        .map(|java| format!("Java {} ({}) — {}", java.major, java.vendor, java.path))
        .collect::<Vec<_>>()
        .join("\n");
    let summary = format!(
        "Lunex Launcher {version}\nОС: {os} ({arch})\nRAM: {memory} МБ\nДанные: {data}\n\nJava:\n{java}\n",
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        data = paths.root.display(),
        java = if java_block.is_empty() { "не найдены".into() } else { java_block },
    );
    zip_text(&mut zip, "system.txt", &summary, options)?;

    let instances = instances::list_instances(&paths).unwrap_or_default();
    if let Ok(raw) = serde_json::to_string_pretty(&instances) {
        zip_text(&mut zip, "instances.json", &raw, options)?;
    }
    let accounts = {
        let connection = state.db.lock();
        db::list_accounts(&connection).unwrap_or_default()
    };
    if let Ok(raw) = serde_json::to_string_pretty(&accounts) {
        zip_text(&mut zip, "accounts.json", &raw, options)?;
    }
    let mut safe_settings = settings;
    safe_settings.curseforge_api_key.clear();
    safe_settings.microsoft_client_id.clear();
    safe_settings.proxy.clear();
    if let Ok(raw) = serde_json::to_string_pretty(&safe_settings) {
        zip_text(&mut zip, "settings.json", &raw, options)?;
    }

    let mut logs: Vec<_> = std::fs::read_dir(paths.logs())
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().map(|e| e == "log").unwrap_or(false))
        .collect();
    logs.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
    });
    for path in logs.into_iter().rev().take(5) {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "log.txt".into());
            let tail: String = raw
                .lines()
                .rev()
                .take(2000)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            zip_text(&mut zip, &format!("logs/{name}"), &tail, options)?;
        }
    }

    zip.finish()?;
    Ok(destination.to_string_lossy().to_string())
}

fn zip_text(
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
pub fn active_account(state: State<'_, AppState>) -> Result<Option<db::AccountRecord>> {
    auth::active_account(&state)
}
