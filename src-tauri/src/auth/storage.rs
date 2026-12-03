
use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};

const SERVICE: &str = "com.lunex";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    pub xuid: Option<String>,
    pub client_id: String,
    pub username: String,
    pub uuid: String,
}

impl StoredTokens {
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now().timestamp() >= self.expires_at - 120
    }
}

fn entry(account_id: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, account_id).map_err(|e| {
        AppError::new(
            "keyring",
            format!(
                "Системное хранилище токенов недоступно: {e}. В Linux убедитесь, что запущен gnome-keyring или KWallet."
            ),
        )
    })
}

pub fn save_tokens(account_id: &str, tokens: &StoredTokens) -> Result<()> {
    let json = serde_json::to_string(tokens)?;
    entry(account_id)?
        .set_password(&json)
        .map_err(|e| AppError::new("keyring", format!("Не удалось сохранить токены: {e}")))
}

pub fn load_tokens(account_id: &str) -> Result<StoredTokens> {
    let raw = entry(account_id)?
        .get_password()
        .map_err(|e| match e {
            keyring::Error::NoEntry => AppError::new(
                "no_tokens",
                "Токены аккаунта не найдены. Войдите в аккаунт заново.",
            ),
            other => AppError::new("keyring", format!("Не удалось прочитать токены: {other}")),
        })?;
    let tokens: StoredTokens = serde_json::from_str(&raw)?;
    Ok(tokens)
}

pub fn delete_tokens(account_id: &str) -> Result<()> {
    match entry(account_id)?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(AppError::new(
            "keyring",
            format!("Не удалось удалить токены: {error}"),
        )),
    }
}

pub fn is_available() -> bool {
    let test_entry = keyring::Entry::new(SERVICE, "__lunex_probe__");
    match test_entry {
        Ok(entry) => match entry.set_password("probe") {
            Ok(()) => {
                let _ = entry.delete_credential();
                true
            }
            Err(_) => false,
        },
        Err(_) => false,
    }
}
