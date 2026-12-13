
pub mod microsoft;
pub mod offline;
pub mod skins;
pub mod storage;

use crate::error::{AppError, Result};
use crate::state::db::{self, AccountRecord};
use crate::state::AppState;
use microsoft::{LoginResult, MinecraftProfile};
use storage::StoredTokens;

pub struct AccountSession {
    pub account: AccountRecord,
    pub access_token: String,
    pub tokens: Option<StoredTokens>,
    pub profile: Option<MinecraftProfile>,
}

pub async fn ensure_session(state: &AppState, account_id: &str) -> Result<AccountSession> {
    let account = {
        let connection = state.db.lock();
        db::get_account(&connection, account_id)?
    }
    .ok_or_else(|| AppError::not_found("Аккаунт не найден"))?;

    if account.kind == "offline" {
        return Ok(AccountSession {
            account,
            access_token: "0".into(),
            tokens: None,
            profile: None,
        });
    }

    let tokens = storage::load_tokens(&account.id)?;
    if !tokens.is_expired() {
        return Ok(AccountSession {
            account,
            access_token: tokens.access_token.clone(),
            tokens: Some(tokens),
            profile: None,
        });
    }

    let settings = state.settings();
    let client_id = if tokens.client_id.trim().is_empty() {
        microsoft::resolve_client_id(&settings.microsoft_client_id)?
    } else {
        tokens.client_id.clone()
    };
    let result = microsoft::refresh_login(&state.client(), &client_id, &tokens.refresh_token).await?;
    persist_login(state, &result)?;

    Ok(AccountSession {
        account: result.account,
        access_token: result.tokens.access_token.clone(),
        tokens: Some(result.tokens),
        profile: Some(result.profile),
    })
}

pub fn persist_login(state: &AppState, result: &LoginResult) -> Result<()> {
    storage::save_tokens(&result.account.id, &result.tokens)?;
    let connection = state.db.lock();
    db::upsert_account(&connection, &result.account)?;
    Ok(())
}

pub fn active_account(state: &AppState) -> Result<Option<AccountRecord>> {
    let settings = state.settings();
    let Some(id) = settings.active_account else {
        return Ok(None);
    };
    let connection = state.db.lock();
    let account = db::get_account(&connection, &id)?;
    if account.is_none() {
        return Ok(None);
    }
    Ok(account)
}

pub fn remove_account(state: &AppState, account_id: &str) -> Result<()> {
    if let Err(error) = storage::delete_tokens(account_id) {
        tracing::warn!("Не удалось удалить токены аккаунта: {}", error.log_line());
    }
    let paths = state.paths();
    let removed = {
        let connection = state.db.lock();
        let account = db::get_account(&connection, account_id)?;
        db::remove_account(&connection, account_id)?;
        account
    };
    let session = crate::lunex_account::load_session(&paths, account_id);
    crate::lunex_account::delete_session(&paths, account_id);
    crate::lunex_account::delete_launcher_session_if(&paths, account_id);
    if let Some(account) = removed {
        crate::skins_service::forget_published(&paths, &account.username);
        if account.kind == "offline" {
            let skin = paths
                .root
                .join("skins")
                .join(format!("{}.png", account.id.replace(':', "_")));
            let _ = std::fs::remove_file(skin);
        }
        let settings = state.settings();
        if account.kind == "offline"
            && account.lunex_account_id.is_some()
            && settings.lunex_skins
        {
            let client = state.client();
            {
                tauri::async_runtime::spawn(async move {
                    let Some(url) = crate::skins_service::resolve(&client, &settings).await else {
                        return;
                    };
                    let Some(session) = session else {
                        return;
                    };
                    if let Err(error) = crate::skins_service::unpublish_offline(
                        &client,
                        &paths,
                        &url,
                        &account.username,
                        &session,
                    )
                    .await
                    {
                        tracing::warn!("Скин не убран из Lunex Skins: {}", error.log_line());
                    }
                });
            }
        }
    }
    Ok(())
}
