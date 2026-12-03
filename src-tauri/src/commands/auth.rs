
use crate::auth::{self, microsoft, offline, skins, storage};
use crate::error::{AppError, Result};
use crate::state::db::{self, AccountRecord};
use crate::state::AppState;
use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

const CSL_SLUG: &str = "customskinloader";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginEvent {
    pub ok: bool,
    pub account: Option<AccountRecord>,
    pub skin_url: Option<String>,
    pub capes: Vec<microsoft::Cape>,
    pub code: Option<String>,
    pub message: Option<String>,
}

fn activate(state: &AppState, account_id: &str) -> Result<()> {
    let mut settings = state.settings();
    settings.active_account = Some(account_id.to_string());
    state.apply_settings(settings)?;
    let connection = state.db.lock();
    db::touch_account(&connection, account_id)?;
    Ok(())
}

fn emit_success(app: &AppHandle, result: &microsoft::LoginResult) {
    let _ = app.emit(
        "auth:device-result",
        LoginEvent {
            ok: true,
            account: Some(result.account.clone()),
            skin_url: result.profile.skin_url(),
            capes: result.profile.capes.clone(),
            code: None,
            message: None,
        },
    );
}

fn emit_error(app: &AppHandle, error: &AppError) {
    let _ = app.emit(
        "auth:device-result",
        LoginEvent {
            ok: false,
            account: None,
            skin_url: None,
            capes: Vec::new(),
            code: Some(error.code.clone()),
            message: Some(error.message.clone()),
        },
    );
}

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountRecord>> {
    let connection = state.db.lock();
    db::list_accounts(&connection)
}

#[tauri::command]
pub fn create_offline_account(state: State<'_, AppState>, username: String) -> Result<AccountRecord> {
    let account = offline::create_offline_account(&username)?;
    {
        let connection = state.db.lock();
        let accounts = db::list_accounts(&connection)?;
        if accounts
            .iter()
            .any(|existing| existing.kind == "offline" && existing.username.eq_ignore_ascii_case(&account.username))
        {
            return Err(AppError::new(
                "account_exists",
                "Оффлайн-аккаунт с таким ником уже добавлен",
            ));
        }
        db::upsert_account(&connection, &account)?;
    }
    let settings = state.settings();
    if settings.active_account.is_none() {
        activate(&state, &account.id)?;
    }
    Ok(account)
}

#[tauri::command]
pub fn set_active_account(state: State<'_, AppState>, account_id: String) -> Result<()> {
    {
        let connection = state.db.lock();
        if db::get_account(&connection, &account_id)?.is_none() {
            return Err(AppError::not_found("Аккаунт не найден"));
        }
    }
    activate(&state, &account_id)
}

#[tauri::command]
pub fn remove_account(state: State<'_, AppState>, account_id: String) -> Result<Option<String>> {
    auth::remove_account(&state, &account_id)?;
    let mut settings = state.settings();
    if settings.active_account.as_deref() == Some(account_id.as_str()) {
        let next = {
            let connection = state.db.lock();
            db::list_accounts(&connection)?.into_iter().next().map(|account| account.id)
        };
        settings.active_account = next.clone();
        state.apply_settings(settings)?;
        return Ok(next);
    }
    Ok(settings.active_account)
}

#[tauri::command]
pub async fn ms_device_start(
    app: AppHandle,
    state: State<'_, AppState>,
    client_id: Option<String>,
) -> Result<microsoft::DeviceCodeInfo> {
    let settings = state.settings();
    let client_id = client_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(settings.microsoft_client_id.clone());
    let client_id = microsoft::resolve_client_id(&client_id)?;
    let http = state.client();
    let device = microsoft::start_device_code(&http, &client_id).await?;

    let app_clone = app.clone();
    let device_code = device.device_code.clone();
    let interval = device.interval;
    let expires_in = device.expires_in;
    tokio::spawn(async move {
        let result = microsoft::wait_for_device_login(
            &http,
            &client_id,
            &device_code,
            interval,
            expires_in,
        )
        .await;
        let state = app_clone.state::<AppState>();
        match result {
            Ok(login) => {
                if let Err(error) = auth::persist_login(&state, &login) {
                    emit_error(&app_clone, &error);
                    return;
                }
                if let Err(error) = activate(&state, &login.account.id) {
                    emit_error(&app_clone, &error);
                    return;
                }
                emit_success(&app_clone, &login);
            }
            Err(error) => emit_error(&app_clone, &error),
        }
    });

    Ok(device)
}

#[tauri::command]
pub async fn ms_browser_login(
    app: AppHandle,
    state: State<'_, AppState>,
    client_id: Option<String>,
) -> Result<AccountRecord> {
    let settings = state.settings();
    let client_id = client_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(settings.microsoft_client_id.clone());
    let client_id = microsoft::resolve_client_id(&client_id)?;
    let result = microsoft::browser_login(&app, &state.client(), &client_id).await?;
    auth::persist_login(&state, &result)?;
    activate(&state, &result.account.id)?;
    Ok(result.account)
}

#[tauri::command]
pub async fn refresh_account(state: State<'_, AppState>, account_id: String) -> Result<AccountRecord> {
    let session = auth::ensure_session(&state, &account_id).await?;
    Ok(session.account)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinData {
    pub skin_url: Option<String>,
    pub skin_model: String,
    pub capes: Vec<microsoft::Cape>,
    pub active_cape: Option<String>,
    #[serde(default)]
    pub applied: Vec<SkinApplyResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinApplyResult {
    pub instance_id: String,
    pub instance_name: String,
    pub ok: bool,
    pub csl_installed: bool,
    pub message: Option<String>,
}

#[tauri::command]
pub async fn get_skin_data(state: State<'_, AppState>, account_id: String) -> Result<SkinData> {
    get_skin_data_inner(state.inner(), &account_id).await
}

async fn get_skin_data_inner(state: &AppState, account_id: &str) -> Result<SkinData> {
    let session = auth::ensure_session(state, account_id).await?;
    if session.account.kind == "offline" {
        let skin_file = state
            .paths()
            .root
            .join("skins")
            .join(format!("{}.png", session.account.id));
        let skin_url = std::fs::read(&skin_file).ok().map(|bytes| {
            format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&bytes)
            )
        });
        return Ok(SkinData {
            skin_url,
            skin_model: session.account.skin_model,
            capes: Vec::new(),
            active_cape: None,
            applied: Vec::new(),
        });
    }
    let profile = microsoft::fetch_profile(&state.client(), &session.access_token).await?;
    let active_cape = profile
        .capes
        .iter()
        .find(|cape| cape.state.eq_ignore_ascii_case("ACTIVE"))
        .map(|cape| cape.id.clone());
    Ok(SkinData {
        skin_url: profile.skin_url(),
        skin_model: profile
            .active_skin()
            .map(|skin| {
                if skin.variant.eq_ignore_ascii_case("SLIM") {
                    "slim".into()
                } else {
                    "classic".into()
                }
            })
            .unwrap_or_else(|| session.account.skin_model.clone()),
        capes: profile.capes,
        active_cape,
        applied: Vec::new(),
    })
}

#[tauri::command]
pub async fn lookup_skin(
    state: State<'_, AppState>,
    name: String,
) -> Result<skins::SkinLookup> {
    skins::lookup_skin(&state.client(), &name).await
}

#[tauri::command]
pub async fn apply_skin_data(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    data_url: String,
    variant: String,
) -> Result<SkinData> {
    let bytes = skins::decode_skin_data_url(&data_url)?;
    apply_skin_bytes(&app, &state, &account_id, bytes, &variant).await
}

#[tauri::command]
pub async fn upload_skin(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    file_path: String,
    variant: String,
) -> Result<SkinData> {
    let bytes = std::fs::read(&file_path)
        .map_err(|e| AppError::io("Не удалось прочитать файл скина", e))?;
    apply_skin_bytes(&app, &state, &account_id, bytes, &variant).await
}

async fn apply_skin_bytes(
    app: &AppHandle,
    state: &State<'_, AppState>,
    account_id: &str,
    bytes: Vec<u8>,
    variant: &str,
) -> Result<SkinData> {
    let session = auth::ensure_session(state, account_id).await?;
    let variant = if variant == "slim" { "slim" } else { "classic" };
    let mut applied: Vec<SkinApplyResult> = Vec::new();

    let skins_dir = state.paths().root.join("skins");
    std::fs::create_dir_all(&skins_dir)
        .map_err(|e| AppError::io("Не удалось создать папку скинов", e))?;
    std::fs::write(skins_dir.join(format!("{account_id}.png")), &bytes)
        .map_err(|e| AppError::io("Не удалось сохранить скин", e))?;

    if session.account.kind == "offline" {
        applied = write_offline_skin(app, state, &session.account.username, &bytes).await?;
    } else {
        microsoft::upload_skin_bytes(&state.client(), &session.access_token, bytes, variant).await?;
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    }

    {
        let connection = state.db.lock();
        if let Some(mut account) = db::get_account(&connection, account_id)? {
            account.skin_model = variant.to_string();
            db::upsert_account(&connection, &account)?;
        }
    }
    let mut data = get_skin_data_inner(state.inner(), account_id).await?;
    data.applied = applied;
    Ok(data)
}

/// Re-applies the locally stored offline skin to an instance right before
/// launch, so skins still work for instances created after the skin was set.
pub(crate) fn sync_offline_skin_for_instance(
    skin_file: &std::path::Path,
    game_dir: &std::path::Path,
    username: &str,
) -> Result<()> {
    let bytes = match std::fs::read(skin_file) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(()),
    };
    let dir = game_dir.join("CustomSkinLoader").join("LocalSkin").join("skins");
    std::fs::create_dir_all(&dir)
        .map_err(|e| AppError::io("Не удалось создать папку локального скина", e))?;
    std::fs::write(dir.join(format!("{username}.png")), &bytes)
        .map_err(|e| AppError::io("Не удалось записать локальный скин", e))?;
    prioritize_local_skin(game_dir)
}

fn prioritize_local_skin(game_dir: &std::path::Path) -> Result<()> {
    let dir = game_dir.join("CustomSkinLoader");
    let path = dir.join("CustomSkinLoader.json");
    std::fs::create_dir_all(&dir)
        .map_err(|e| AppError::io("Не удалось создать папку CustomSkinLoader", e))?;

    let local = serde_json::json!({
        "name": "LocalSkin",
        "type": "Legacy",
        "checkPNG": "false",
        "skin": "LocalSkin/skins/{USERNAME}.png",
        "model": "auto",
        "cape": "LocalSkin/capes/{USERNAME}.png",
        "elytra": "LocalSkin/elytras/{USERNAME}.png"
    });
    let game_profile = serde_json::json!({ "name": "GameProfile", "type": "GameProfile" });
    let mojang = serde_json::json!({
        "name": "Mojang",
        "type": "MojangAPI",
        "apiRoot": "https://api.mojang.com/",
        "sessionRoot": "https://sessionserver.mojang.com/"
    });

    let mut root = if path.exists() {
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .filter(|value| {
                value
                    .get("loadlist")
                    .map(|list| list.is_array())
                    .unwrap_or(false)
            })
            .unwrap_or_else(|| {
                serde_json::json!({ "loadlist": [game_profile.clone(), mojang.clone()] })
            })
    } else {
        serde_json::json!({ "loadlist": [game_profile.clone(), mojang.clone()] })
    };

    let Some(list) = root.get_mut("loadlist").and_then(|value| value.as_array_mut()) else {
        return Ok(());
    };
    list.retain(|entry| entry.get("name").and_then(|name| name.as_str()) != Some("LocalSkin"));
    list.insert(0, local);

    let json = serde_json::to_string_pretty(&root)?;
    std::fs::write(&path, json)
        .map_err(|e| AppError::io("Не удалось сохранить конфиг CustomSkinLoader", e))?;
    Ok(())
}

async fn write_offline_skin(
    app: &AppHandle,
    state: &State<'_, AppState>,
    username: &str,
    bytes: &[u8],
) -> Result<Vec<SkinApplyResult>> {
    let paths = state.paths();
    let instances = crate::instances::list_instances(&paths)?;
    let total = instances.len();
    let mut results = Vec::new();

    for (index, instance) in instances.iter().enumerate() {
        let _ = app.emit(
            "task:progress",
            serde_json::json!({
                "id": "offline-skin",
                "title": "Применение скина",
                "message": format!("Сборка «{}»…", instance.name),
                "progress": index as f64 / total.max(1) as f64
            }),
        );

        if instance.loader.is_vanilla() {
            results.push(SkinApplyResult {
                instance_id: instance.id.clone(),
                instance_name: instance.name.clone(),
                ok: false,
                csl_installed: false,
                message: Some("нужен Fabric, Quilt, Forge или NeoForge".into()),
            });
            continue;
        }

        let mods_dir = crate::instances::mods_dir(instance, &paths);
        let has_csl = std::fs::read_dir(&mods_dir)
            .map(|entries| {
                entries
                    .filter_map(std::result::Result::ok)
                    .any(|entry| {
                        entry
                            .file_name()
                            .to_string_lossy()
                            .to_lowercase()
                            .contains("customskinloader")
                    })
            })
            .unwrap_or(false);
        let mut csl_installed = false;

        if !has_csl {
            let settings = state.settings();
            let http = state.client();
            let provider = match crate::content::provider(&http, &settings, "modrinth") {
                Ok(provider) => provider,
                Err(error) => {
                    results.push(SkinApplyResult {
                        instance_id: instance.id.clone(),
                        instance_name: instance.name.clone(),
                        ok: false,
                        csl_installed: false,
                        message: Some(error.message),
                    });
                    continue;
                }
            };
            let project_id = match provider.project(CSL_SLUG).await {
                Ok(project) => project.project.id,
                Err(error) => {
                    results.push(SkinApplyResult {
                        instance_id: instance.id.clone(),
                        instance_name: instance.name.clone(),
                        ok: false,
                        csl_installed: false,
                        message: Some(format!("CustomSkinLoader: {}", error.message)),
                    });
                    continue;
                }
            };
            match crate::content::install_project(
                app,
                state.inner(),
                instance,
                &paths,
                "modrinth",
                &project_id,
                None,
                "mod",
                None,
            )
            .await
            {
                Ok(_) => csl_installed = true,
                Err(error) => {
                    results.push(SkinApplyResult {
                        instance_id: instance.id.clone(),
                        instance_name: instance.name.clone(),
                        ok: false,
                        csl_installed: false,
                        message: Some(format!("CustomSkinLoader: {}", error.message)),
                    });
                    continue;
                }
            }
        }

        let local_skin_dir = instance
            .game_dir(&paths)
            .join("CustomSkinLoader")
            .join("LocalSkin")
            .join("skins");
        let write_result = std::fs::create_dir_all(&local_skin_dir).and_then(|()| {
            std::fs::write(
                local_skin_dir.join(format!("{username}.png")),
                bytes,
            )
        });
        match write_result {
            Ok(()) => {
                if let Err(error) = prioritize_local_skin(&instance.game_dir(&paths)) {
                    tracing::warn!(
                        "Не удалось обновить конфиг CustomSkinLoader для «{}»: {}",
                        instance.name,
                        error.log_line()
                    );
                }
                let _ = app.emit("mods:changed", &instance.id);
                results.push(SkinApplyResult {
                    instance_id: instance.id.clone(),
                    instance_name: instance.name.clone(),
                    ok: true,
                    csl_installed,
                    message: None,
                });
            }
            Err(error) => {
                results.push(SkinApplyResult {
                    instance_id: instance.id.clone(),
                    instance_name: instance.name.clone(),
                    ok: false,
                    csl_installed,
                    message: Some(format!("не удалось записать скин: {error}")),
                });
            }
        }
    }

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "offline-skin",
            "title": "Применение скина",
            "message": "Готово",
            "progress": 1.0
        }),
    );
    Ok(results)
}

#[tauri::command]
pub async fn set_cape(
    state: State<'_, AppState>,
    account_id: String,
    cape_id: Option<String>,
) -> Result<()> {
    let session = auth::ensure_session(&state, &account_id).await?;
    if session.account.kind == "offline" {
        return Err(AppError::new(
            "offline_cape",
            "Плащи доступны только для аккаунтов Microsoft",
        ));
    }
    microsoft::set_cape(&state.client(), &session.access_token, cape_id.as_deref()).await
}

#[tauri::command]
pub fn keyring_available() -> bool {
    storage::is_available()
}
