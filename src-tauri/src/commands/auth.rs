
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
pub struct LunexRegisterOutcome {
    pub account: AccountRecord,
    pub email_verification_sent: bool,
}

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

/// Removes the local game profile that mirrors a Lunex account after the
/// remote session or account is gone. Microsoft accounts are only unlinked.
fn drop_local_lunex_profile(
    state: &State<'_, AppState>,
    account_id: &str,
    remove_skin: bool,
) -> Result<()> {
    let removed = {
        let connection = state.db.lock();
        let account = db::get_account(&connection, account_id)?;
        match account {
            Some(account) if account.kind == "offline" => {
                db::remove_account(&connection, account_id)?;
                Some(account)
            }
            Some(mut account) => {
                account.lunex_account_id = None;
                db::upsert_account(&connection, &account)?;
                None
            }
            None => None,
        }
    };
    let paths = state.paths();
    crate::lunex_account::delete_session(&paths, account_id);
    crate::lunex_account::delete_launcher_session_if(&paths, account_id);
    if let Some(account) = removed {
        crate::skins_service::forget_published(&paths, &account.username);
        if remove_skin {
            let skin = paths
                .root
                .join("skins")
                .join(format!("{}.png", account_id.replace(':', "_")));
            let _ = std::fs::remove_file(skin);
        }
    }
    let mut settings = state.settings();
    if settings.active_account.as_deref() == Some(account_id) {
        let next = {
            let connection = state.db.lock();
            db::list_accounts(&connection)?
                .into_iter()
                .next()
                .map(|account| account.id)
        };
        settings.active_account = next;
        state.apply_settings(settings)?;
    }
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
    let accounts = {
        let connection = state.db.lock();
        db::list_accounts(&connection)?
    };
    let paths = state.paths();
    for account in &accounts {
        if account.kind == "offline" {
            // Migrates legacy NTFS alternate-data-stream skins to regular files.
            let _ = local_skin_file(&paths, &account.id);
        }
    }
    Ok(accounts)
}

/// Creates or updates the local offline profile that represents a Lunex
/// account. Lunex accounts are normal offline Minecraft accounts, but their
/// nickname is owned by the server and cannot be created anonymously.
fn ensure_lunex_account(
    state: &State<'_, AppState>,
    remote: &crate::lunex_account::LunexAccount,
    token: &str,
) -> Result<AccountRecord> {
    let paths = state.paths();
    let existing = {
        let connection = state.db.lock();
        db::list_accounts(&connection)?.into_iter().find(|account| {
            account.lunex_account_id.as_deref() == Some(remote.id.as_str())
                || (account.kind == "offline"
                    && account.username.eq_ignore_ascii_case(&remote.name))
        })
    };
    let mut account = match existing {
        Some(account) => {
            if !account.username.eq_ignore_ascii_case(&remote.name) {
                crate::skins_service::forget_published(&paths, &account.username);
            }
            account
        }
        None => offline::create_offline_account(&remote.name)?,
    };
    account.username = remote.name.clone();
    account.uuid = offline::normalize_uuid(&remote.uuid);
    account.lunex_account_id = Some(remote.id.clone());
    crate::lunex_account::save_session(&paths, &account.id, token)?;
    {
        let connection = state.db.lock();
        db::upsert_account(&connection, &account)?;
    }
    let active_exists = match state.settings().active_account {
        Some(active) => {
            let connection = state.db.lock();
            db::get_account(&connection, &active)?.is_some()
        }
        None => false,
    };
    if !active_exists {
        activate(state, &account.id)?;
    }
    Ok(account)
}

#[tauri::command]
pub fn create_offline_account(
    state: State<'_, AppState>,
    username: String,
) -> Result<AccountRecord> {
    let account = offline::create_offline_account(&username)?;
    {
        let connection = state.db.lock();
        let accounts = db::list_accounts(&connection)?;
        if accounts.iter().any(|existing| {
            existing.kind == "offline"
                && existing.username.eq_ignore_ascii_case(&account.username)
        }) {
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
pub fn rename_offline_account(
    state: State<'_, AppState>,
    account_id: String,
    username: String,
) -> Result<AccountRecord> {
    let username = username.trim().to_string();
    offline::validate_username(&username)?;
    let paths = state.paths();
    let (old, was_active) = {
        let connection = state.db.lock();
        let Some(account) = db::get_account(&connection, &account_id)? else {
            return Err(AppError::new("account_missing", "Аккаунт не найден"));
        };
        if account.kind != "offline" {
            return Err(AppError::new(
                "account_rename",
                "Переименовать можно только офлайн-аккаунт",
            ));
        }
        if account.username == username {
            return Ok(account);
        }
        let exists = db::list_accounts(&connection)?.into_iter().any(|other| {
            other.id != account_id && other.username.eq_ignore_ascii_case(&username)
        });
        if exists {
            return Err(AppError::new(
                "account_exists",
                "Офлайн-аккаунт с таким ником уже добавлен",
            ));
        }
        let was_active = state.settings().active_account.as_deref() == Some(account_id.as_str());
        (account, was_active)
    };

    let uuid = offline::offline_uuid(&username);
    let new_id = format!("offline:{uuid}");
    let mut updated = old;
    let previous_name = updated.username.clone();
    updated.id = new_id.clone();
    updated.username = username;
    updated.uuid = uuid;
    updated.lunex_account_id = None;
    updated.last_used = chrono::Utc::now().timestamp();

    {
        let connection = state.db.lock();
        db::upsert_account(&connection, &updated)?;
        db::remove_account(&connection, &account_id)?;
    }

    let old_skin = local_skin_file(&paths, &account_id);
    let new_skin = local_skin_file(&paths, &updated.id);
    if old_skin.is_file() && old_skin != new_skin {
        let _ = std::fs::remove_file(&new_skin);
        if let Err(error) = std::fs::rename(&old_skin, &new_skin) {
            tracing::warn!("Не удалось перенести файл скина: {error}");
        }
    }
    crate::lunex_account::delete_session(&paths, &account_id);
    crate::lunex_account::delete_launcher_session_if(&paths, &account_id);
    crate::skins_service::forget_published(&paths, &previous_name);
    crate::skins_service::forget_published(&paths, &updated.username);

    if state.settings().lunex_skins {
        let paths = paths.clone();
        let settings = state.settings();
        let client = state.client();
        tauri::async_runtime::spawn(async move {
            let Some(url) = crate::skins_service::resolve(&client, &settings).await else {
                return;
            };
            if let Err(error) = crate::skins_service::unpublish_offline_anonymous(
                &client,
                &paths,
                &url,
                &previous_name,
            )
            .await
            {
                tracing::warn!("Старый скин не убран из Lunex Skins: {}", error.log_line());
            }
        });
    }

    if was_active {
        activate(&state, &new_id)?;
    }
    Ok(updated)
}

#[tauri::command]
pub async fn lunex_register(
    state: State<'_, AppState>,
    name: String,
    password: String,
    email: Option<String>,
) -> Result<LunexRegisterOutcome> {
    offline::validate_username(&name)?;
    let name = name.trim();
    {
        let connection = state.db.lock();
        let accounts = db::list_accounts(&connection)?;
        if accounts
            .iter()
            .any(|existing| existing.username.eq_ignore_ascii_case(name))
        {
            return Err(AppError::new(
                "account_exists",
                "Аккаунт с таким ником уже добавлен. Войдите в него.",
            ));
        }
    }

    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    let auth = crate::lunex_account::register(
        &state.client(),
        &url,
        name,
        &password,
        email.as_deref().filter(|value| !value.trim().is_empty()),
    )
    .await?;

    let account = ensure_lunex_account(&state, &auth.account, &auth.token)?;
    crate::lunex_account::save_launcher_session(&state.paths(), &auth.token, &auth.account)?;
    Ok(LunexRegisterOutcome {
        account,
        email_verification_sent: auth.email_verification_sent,
    })
}

#[tauri::command]
pub async fn lunex_login(
    state: State<'_, AppState>,
    name: String,
    password: String,
) -> Result<AccountRecord> {
    offline::validate_username(&name)?;
    let name = name.trim();
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    let auth = crate::lunex_account::login(&state.client(), &url, name, &password).await?;

    let account = ensure_lunex_account(&state, &auth.account, &auth.token)?;
    crate::lunex_account::save_launcher_session(&state.paths(), &auth.token, &auth.account)?;
    Ok(account)
}

/// Validates the launcher-wide Lunex session. The account list may contain
/// Microsoft accounts, but the launcher itself requires a Lunex login.
#[tauri::command]
pub async fn lunex_gate_status(
    state: State<'_, AppState>,
) -> Result<Option<crate::lunex_account::LunexAccount>> {
    let paths = state.paths();
    let url = crate::skins_service::resolve(&state.client(), &state.settings()).await;

    if let Some(session) = crate::lunex_account::load_launcher_session(&paths) {
        let local_exists = {
            let connection = state.db.lock();
            db::list_accounts(&connection)?.iter().any(|account| {
                account.kind == "offline"
                    && account.lunex_account_id.as_deref() == Some(session.account.id.as_str())
            })
        };
        let Some(url) = url.as_deref() else {
            return Ok(local_exists.then_some(session.account));
        };
        return match crate::lunex_account::info(&state.client(), url, &session.token).await {
            Ok(info) => {
                ensure_lunex_account(&state, &info.account, &session.token)?;
                crate::lunex_account::save_launcher_session(
                    &paths,
                    &session.token,
                    &info.account,
                )?;
                Ok(Some(info.account))
            }
            Err(error)
                if matches!(
                    error.code.as_str(),
                    "session_invalid" | "session_expired" | "account_required"
                ) =>
            {
                crate::lunex_account::delete_launcher_session(&paths);
                Ok(None)
            }
            Err(error) if local_exists => {
                tracing::warn!("Проверка сессии Lunex: {}", error.log_line());
                Ok(Some(session.account))
            }
            Err(error) => Err(error),
        };
    }

    // Migration path for accounts created by 1.5.x: use an existing per-account
    // token as the launcher session instead of forcing another login.
    let accounts = {
        let connection = state.db.lock();
        db::list_accounts(&connection)?
    };
    for account in accounts.into_iter().filter(|account| {
        account.kind == "offline" && account.lunex_account_id.is_some()
    }) {
        let Some(token) = crate::lunex_account::load_session(&paths, &account.id) else {
            continue;
        };
        let Some(url) = url.as_deref() else {
            continue;
        };
        if let Ok(info) = crate::lunex_account::info(&state.client(), url, &token).await {
            ensure_lunex_account(&state, &info.account, &token)?;
            crate::lunex_account::save_launcher_session(&paths, &token, &info.account)?;
            return Ok(Some(info.account));
        }
    }
    Ok(None)
}

#[tauri::command]
pub async fn lunex_forgot_password(state: State<'_, AppState>, email: String) -> Result<()> {
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    crate::lunex_account::forgot_password(&state.client(), &url, email.trim()).await
}

#[tauri::command]
pub async fn lunex_resend_verification(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<()> {
    let paths = state.paths();
    let token = crate::lunex_account::load_session(&paths, &account_id).ok_or_else(|| {
        AppError::new(
            "lunex_session",
            "Сессия истекла. Войдите в аккаунт Lunex заново.",
        )
    })?;
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    crate::lunex_account::resend_verification(&state.client(), &url, &token).await
}

#[tauri::command]
pub async fn lunex_set_email(
    state: State<'_, AppState>,
    account_id: String,
    email: String,
) -> Result<crate::lunex_account::LunexEmailOutcome> {
    let email = email.trim();
    if email.is_empty() {
        return Err(AppError::new("invalid_email", "Укажите адрес почты."));
    }
    let paths = state.paths();
    let token = crate::lunex_account::load_session(&paths, &account_id).ok_or_else(|| {
        AppError::new(
            "lunex_session",
            "Сессия истекла. Войдите в аккаунт Lunex заново.",
        )
    })?;
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    let outcome =
        crate::lunex_account::update_email(&state.client(), &url, &token, email).await?;
    if let Some(session) = crate::lunex_account::load_launcher_session(&paths) {
        if session.account.id == outcome.account.id {
            crate::lunex_account::save_launcher_session(&paths, &token, &outcome.account)?;
        }
    }
    Ok(outcome)
}

#[tauri::command]
pub async fn lunex_logout(state: State<'_, AppState>, account_id: String) -> Result<()> {
    let paths = state.paths();
    let account = {
        let connection = state.db.lock();
        db::get_account(&connection, &account_id)?
    };
    if let Some(token) = crate::lunex_account::load_session(&paths, &account_id) {
        if let Some(url) = crate::skins_service::resolve(&state.client(), &state.settings()).await
        {
            if let Some(account) = &account {
                if let Err(error) = crate::skins_service::unpublish_offline(
                    &state.client(),
                    &paths,
                    &url,
                    &account.username,
                    &token,
                )
                .await
                {
                    tracing::warn!("Скин не убран из Lunex Skins: {}", error.log_line());
                }
                crate::skins_service::forget_published(&paths, &account.username);
            }
            if let Err(error) =
                crate::lunex_account::logout(&state.client(), &url, &token).await
            {
                tracing::warn!("Выход из Lunex: {}", error.log_line());
            }
        }
        crate::lunex_account::delete_session(&paths, &account_id);
        crate::lunex_account::delete_launcher_session_if(&paths, &account_id);
    }
    drop_local_lunex_profile(&state, &account_id, false)?;
    Ok(())
}

#[tauri::command]
pub async fn lunex_account_info(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<crate::lunex_account::LunexAccountInfo> {
    let paths = state.paths();
    let token = crate::lunex_account::load_session(&paths, &account_id).ok_or_else(|| {
        AppError::new(
            "lunex_session",
            "Аккаунт Lunex не привязан или сессия истекла. Войдите заново.",
        )
    })?;
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    crate::lunex_account::info(&state.client(), &url, &token).await
}

#[tauri::command]
pub async fn lunex_rename(
    state: State<'_, AppState>,
    account_id: String,
    name: String,
) -> Result<AccountRecord> {
    offline::validate_username(&name)?;
    let name = name.trim();
    {
        let connection = state.db.lock();
        let accounts = db::list_accounts(&connection)?;
        if accounts.iter().any(|account| {
            account.id != account_id && account.username.eq_ignore_ascii_case(name)
        }) {
            return Err(AppError::new(
                "account_exists",
                "Аккаунт с таким ником уже добавлен",
            ));
        }
    }
    let paths = state.paths();
    let token = crate::lunex_account::load_session(&paths, &account_id).ok_or_else(|| {
        AppError::new(
            "lunex_session",
            "Аккаунт Lunex не привязан или сессия истекла. Войдите заново.",
        )
    })?;
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    let updated = crate::lunex_account::rename(&state.client(), &url, &token, name).await?;

    let connection = state.db.lock();
    let mut account = db::get_account(&connection, &account_id)?
        .ok_or_else(|| AppError::not_found("Аккаунт не найден"))?;
    let previous_name = account.username.clone();
    account.username = updated.name.clone();
    account.uuid = offline::normalize_uuid(&updated.uuid);
    account.lunex_account_id = Some(updated.id.clone());
    db::upsert_account(&connection, &account)?;
    drop(connection);
    if let Some(session) = crate::lunex_account::load_launcher_session(&paths) {
        if session.account.id == updated.id {
            crate::lunex_account::save_launcher_session(&paths, &token, &updated)?;
        }
    }
    if !previous_name.eq_ignore_ascii_case(&account.username) {
        crate::skins_service::forget_published(&paths, &previous_name);
        crate::skins_service::forget_published(&paths, &account.username);
    }
    Ok(account)
}

#[tauri::command]
pub async fn lunex_delete_account(
    state: State<'_, AppState>,
    account_id: String,
    password: String,
) -> Result<()> {
    let paths = state.paths();
    let token = crate::lunex_account::load_session(&paths, &account_id).ok_or_else(|| {
        AppError::new(
            "lunex_session",
            "Аккаунт Lunex не привязан или сессия истекла. Войдите заново.",
        )
    })?;
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    crate::lunex_account::delete(&state.client(), &url, &token, &password).await?;
    drop_local_lunex_profile(&state, &account_id, true)?;
    Ok(())
}

#[tauri::command]
pub async fn lunex_sync_accounts(
    state: State<'_, AppState>,
) -> Result<Vec<AccountRecord>> {
    let Some(url) = crate::skins_service::resolve(&state.client(), &state.settings()).await else {
        let connection = state.db.lock();
        return db::list_accounts(&connection);
    };
    let paths = state.paths();
    let accounts = {
        let connection = state.db.lock();
        db::list_accounts(&connection)?
    };
    for account in accounts
        .iter()
        .filter(|account| account.kind == "offline" && account.lunex_account_id.is_some())
    {
        let Some(token) = crate::lunex_account::load_session(&paths, &account.id) else {
            continue;
        };
        match crate::lunex_account::info(&state.client(), &url, &token).await {
            Ok(info) => {
                let uuid = offline::normalize_uuid(&info.account.uuid);
                if account.username == info.account.name
                    && account.uuid.eq_ignore_ascii_case(&uuid)
                {
                    continue;
                }
                let previous = account.username.clone();
                let connection = state.db.lock();
                if let Some(mut local) = db::get_account(&connection, &account.id)? {
                    local.username = info.account.name.clone();
                    local.uuid = uuid;
                    local.lunex_account_id = Some(info.account.id.clone());
                    db::upsert_account(&connection, &local)?;
                    drop(connection);
                    if let Some(session) = crate::lunex_account::load_launcher_session(&paths) {
                        if session.account.id == info.account.id {
                            crate::lunex_account::save_launcher_session(
                                &paths,
                                &token,
                                &info.account,
                            )?;
                        }
                    }
                    crate::skins_service::forget_published(&paths, &previous);
                    crate::skins_service::forget_published(&paths, &local.username);
                }
            }
            Err(error)
                if matches!(
                    error.code.as_str(),
                    "session_invalid" | "session_expired" | "account_required"
                ) =>
            {
                crate::lunex_account::delete_session(&paths, &account.id);
                crate::lunex_account::delete_launcher_session_if(&paths, &account.id);
                drop_local_lunex_profile(&state, &account.id, false)?;
            }
            Err(error) => {
                tracing::warn!("Синхронизация аккаунта Lunex: {}", error.log_line());
            }
        }
    }
    let connection = state.db.lock();
    db::list_accounts(&connection)
}

#[tauri::command]
pub async fn lunex_gallery(
    state: State<'_, AppState>,
    cursor: Option<String>,
) -> Result<crate::lunex_account::GalleryPage> {
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    crate::lunex_account::gallery(&state.client(), &url, cursor.as_deref()).await
}

#[tauri::command]
pub async fn apply_gallery_skin(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    texture_url: String,
    variant: String,
) -> Result<SkinData> {
    let url = crate::skins_service::resolve(&state.client(), &state.settings())
        .await
        .ok_or_else(|| {
            AppError::new(
                "service_unreachable",
                "Сервис Lunex недоступен: ни один адрес не отвечает. Проверьте сеть или VPN.",
            )
        })?;
    let prefix = format!("{}/textures/", url.trim_end_matches('/'));
    if !texture_url.starts_with(&prefix) {
        return Err(AppError::new(
            "invalid_texture",
            "Некорректная ссылка на скин из галереи",
        ));
    }
    let response = state
        .client()
        .get(&texture_url)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось скачать скин из галереи", e))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "invalid_texture",
            format!("Галерея Lunex: HTTP {}", response.status()),
        ));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| AppError::http("Не удалось прочитать скин из галереи", e))?;
    if bytes.is_empty() || bytes.len() > 128 * 1024 {
        return Err(AppError::new(
            "invalid_texture",
            "Скин из галереи имеет недопустимый размер",
        ));
    }
    apply_skin_bytes(&app, &state, &account_id, bytes.to_vec(), &variant).await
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
    #[serde(default)]
    pub lunex_published: bool,
    pub lunex_message: Option<String>,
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
        let paths = state.paths();
        let skin_file = local_skin_file(&paths, &session.account.id);
        let bytes = std::fs::read(&skin_file).ok();
        let lunex_published = state.settings().lunex_skins
            && bytes
                .as_ref()
                .map(|value| {
                    crate::skins_service::is_published(&paths, &session.account.username, value)
                })
                .unwrap_or(false);
        let skin_url = bytes.map(|bytes| {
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
            lunex_published,
            lunex_message: None,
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
        lunex_published: false,
        lunex_message: None,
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
    let mut lunex_published = false;
    let mut lunex_message: Option<String> = None;

    let paths = state.paths();
    let skins_dir = paths.root.join("skins");
    std::fs::create_dir_all(&skins_dir)
        .map_err(|e| AppError::io("Не удалось создать папку скинов", e))?;
    let skin_file = local_skin_file(&paths, account_id);
    std::fs::write(&skin_file, &bytes)
        .map_err(|e| AppError::io("Не удалось сохранить скин", e))?;

    if session.account.kind == "offline" {
        let settings = state.settings();
        let lunex_url = if settings.lunex_skins {
            crate::skins_service::resolve(&state.client(), &settings).await
        } else {
            None
        };
        if let Some(url) = &lunex_url {
            let token = crate::lunex_account::load_session(&paths, account_id);
            match crate::skins_service::publish_offline_auto(
                &state.client(),
                &paths,
                url,
                &session.account.username,
                variant,
                &bytes,
                token.as_deref(),
            )
            .await
            {
                Ok(()) => lunex_published = true,
                Err(error) => {
                    tracing::warn!("Публикация скина в Lunex Skins: {}", error.log_line());
                    lunex_message = Some(error.message);
                }
            }
        }
        applied = write_offline_skin(
            app,
            state,
            &session.account.username,
            &bytes,
            lunex_url.as_deref(),
            lunex_published,
            lunex_message.as_deref(),
        )
        .await?;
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
    data.lunex_published = lunex_published;
    data.lunex_message = lunex_message;
    Ok(data)
}

/// Path to the locally stored skin for an account.
///
/// Older versions stored offline skins in an NTFS alternate data stream
/// (`offline:<uuid>.png`). Those paths are not portable, so 1.5.4 migrates
/// them to a regular file (`offline_<uuid>.png`) on first access.
pub(crate) fn local_skin_file(
    paths: &crate::state::paths::Paths,
    account_id: &str,
) -> std::path::PathBuf {
    let dir = paths.root.join("skins");
    let safe = account_id.replace(':', "_");
    let path = dir.join(format!("{safe}.png"));
    if path.is_file() {
        return path;
    }
    let legacy = dir.join(format!("{account_id}.png"));
    if legacy != path {
        if let Ok(bytes) = std::fs::read(&legacy) {
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::write(&path, &bytes).is_ok() {
                let _ = std::fs::remove_file(&legacy);
                tracing::info!("Скин аккаунта перенесён в {}", path.display());
                return path;
            }
        }
    }
    path
}

/// Re-applies the locally stored offline skin to an instance right before
/// launch, so skins still work for instances created after the skin was set.
pub(crate) fn sync_offline_skin_for_instance(
    skin_file: &std::path::Path,
    game_dir: &std::path::Path,
    username: &str,
    lunex_url: Option<&str>,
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
    prioritize_local_skin(game_dir, lunex_url)
}

fn prioritize_local_skin(game_dir: &std::path::Path, lunex_url: Option<&str>) -> Result<()> {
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
    list.retain(|entry| {
        let name = entry.get("name").and_then(|name| name.as_str());
        name != Some("LocalSkin") && name != Some("Lunex")
    });
    list.insert(0, local);
    if let Some(url) = lunex_url {
        list.insert(
            1,
            serde_json::json!({
                "name": "Lunex",
                "type": "CustomSkinAPI",
                "root": format!("{}/skins/", url.trim_end_matches('/'))
            }),
        );
    }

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
    lunex_url: Option<&str>,
    lunex_published: bool,
    lunex_message: Option<&str>,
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
                ok: lunex_published,
                csl_installed: false,
                message: if lunex_published {
                    None
                } else {
                    Some(lunex_message.map(str::to_string).unwrap_or_else(|| {
                        if lunex_url.is_some() {
                            "нужен Fabric, Quilt, Forge или NeoForge".into()
                        } else {
                            "публикация в Lunex Skins отключена в настройках".into()
                        }
                    }))
                },
            });
            continue;
        }

        let mods_dir = crate::instances::mods_dir(instance, &paths);
        let has_csl = std::fs::read_dir(&mods_dir)
            .map(|entries| {
                entries.filter_map(std::result::Result::ok).any(|entry| {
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
        let write_result = std::fs::create_dir_all(&local_skin_dir)
            .and_then(|()| std::fs::write(local_skin_dir.join(format!("{username}.png")), bytes));
        match write_result {
            Ok(()) => {
                if let Err(error) = prioritize_local_skin(&instance.game_dir(&paths), lunex_url) {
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
