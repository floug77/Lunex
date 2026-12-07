use crate::error::{AppError, Result};
use crate::state::paths::Paths;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunexAccount {
    pub id: String,
    pub name: String,
    pub uuid: String,
    pub email: Option<String>,
    #[serde(default)]
    pub email_verified: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSession {
    pub token: String,
    pub account: LunexAccount,
    pub saved_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunexAuth {
    pub token: String,
    pub account: LunexAccount,
    #[serde(default)]
    pub email_verification_sent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunexEmailOutcome {
    pub account: LunexAccount,
    #[serde(default)]
    pub email_verification_sent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GallerySkin {
    pub id: String,
    pub name: String,
    pub uuid: String,
    pub model: String,
    pub hash: String,
    pub texture_url: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryPage {
    pub items: Vec<GallerySkin>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunexSkin {
    pub hash: String,
    pub model: String,
    pub updated_at: i64,
    pub texture_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunexAccountInfo {
    pub account: LunexAccount,
    pub skin: Option<LunexSkin>,
}

fn session_path(paths: &Paths, account_id: &str) -> PathBuf {
    let safe: String = account_id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    paths
        .root
        .join("skins")
        .join("lunex")
        .join(format!("{safe}.token"))
}

pub fn save_session(paths: &Paths, account_id: &str, token: &str) -> Result<()> {
    let path = session_path(paths, account_id);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::io("Не удалось создать папку сессий Lunex", e))?;
    }
    let temp = path.with_extension("token.part");
    std::fs::write(&temp, token)
        .map_err(|e| AppError::io("Не удалось сохранить сессию Lunex", e))?;
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&temp, &path)
        .map_err(|e| AppError::io("Не удалось установить сессию Lunex", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn load_session(paths: &Paths, account_id: &str) -> Option<String> {
    let token = std::fs::read_to_string(session_path(paths, account_id)).ok()?;
    let token = token.trim().to_string();
    if token.len() >= 16 {
        Some(token)
    } else {
        None
    }
}

pub fn delete_session(paths: &Paths, account_id: &str) {
    let _ = std::fs::remove_file(session_path(paths, account_id));
}

fn launcher_path(paths: &Paths) -> PathBuf {
    paths
        .root
        .join("skins")
        .join("lunex")
        .join("launcher.json")
}

pub fn save_launcher_session(paths: &Paths, token: &str, account: &LunexAccount) -> Result<()> {
    let path = launcher_path(paths);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::io("Не удалось создать папку сессий Lunex", e))?;
    }
    let session = LauncherSession {
        token: token.to_string(),
        account: account.clone(),
        saved_at: now_millis(),
    };
    let raw = serde_json::to_vec(&session)
        .map_err(|e| AppError::new("lunex_session", format!("Не удалось сохранить сессию: {e}")))?;
    let temp = path.with_extension("json.part");
    std::fs::write(&temp, raw)
        .map_err(|e| AppError::io("Не удалось сохранить сессию Lunex", e))?;
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&temp, &path)
        .map_err(|e| AppError::io("Не удалось установить сессию Lunex", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn load_launcher_session(paths: &Paths) -> Option<LauncherSession> {
    let raw = std::fs::read_to_string(launcher_path(paths)).ok()?;
    let session: LauncherSession = serde_json::from_str(&raw).ok()?;
    if session.token.len() >= 16 {
        Some(session)
    } else {
        None
    }
}

pub fn delete_launcher_session(paths: &Paths) {
    let _ = std::fs::remove_file(launcher_path(paths));
}

pub fn delete_launcher_session_if(paths: &Paths, account_id: &str) {
    if load_launcher_session(paths)
        .map(|session| session.account.id == account_id)
        .unwrap_or(false)
    {
        delete_launcher_session(paths);
    }
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

async fn parse_response<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T> {
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    let value: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let code = value["error"]
            .as_str()
            .filter(|value| !value.is_empty())
            .unwrap_or("lunex_account");
        let message = value["errorMessage"]
            .as_str()
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Lunex Skins: HTTP {status}"));
        return Err(AppError::new(code, message));
    }
    serde_json::from_value(value)
        .map_err(|error| AppError::new("lunex_account", format!("Некорректный ответ сервера: {error}")))
}

pub async fn check_name(http: &reqwest::Client, url: &str, name: &str) -> Result<bool> {
    let response = http
        .get(format!("{url}/api/account/check"))
        .query(&[("name", name)])
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось проверить ник в Lunex", e))?;
    let value: serde_json::Value = parse_response(response).await?;
    Ok(value["registered"].as_bool().unwrap_or(false))
}

pub async fn register(
    http: &reqwest::Client,
    url: &str,
    name: &str,
    password: &str,
    email: Option<&str>,
) -> Result<LunexAuth> {
    let response = http
        .post(format!("{url}/api/account/register"))
        .json(&json!({ "name": name, "password": password, "email": email }))
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось зарегистрировать аккаунт Lunex", e))?;
    parse_response(response).await
}

pub async fn login(
    http: &reqwest::Client,
    url: &str,
    name: &str,
    password: &str,
) -> Result<LunexAuth> {
    let response = http
        .post(format!("{url}/api/account/login"))
        .json(&json!({ "name": name, "password": password }))
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось войти в аккаунт Lunex", e))?;
    parse_response(response).await
}

pub async fn logout(http: &reqwest::Client, url: &str, token: &str) -> Result<()> {
    let response = http
        .post(format!("{url}/api/account/logout"))
        .bearer_auth(token)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось выйти из аккаунта Lunex", e))?;
    let _: serde_json::Value = parse_response(response).await?;
    Ok(())
}

pub async fn rename(
    http: &reqwest::Client,
    url: &str,
    token: &str,
    name: &str,
) -> Result<LunexAccount> {
    let response = http
        .patch(format!("{url}/api/account"))
        .bearer_auth(token)
        .json(&json!({ "name": name }))
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось сменить ник в Lunex", e))?;
    let value: serde_json::Value = parse_response(response).await?;
    serde_json::from_value(value["account"].clone())
        .map_err(|error| AppError::new("lunex_account", format!("Некорректный ответ сервера: {error}")))
}

pub async fn update_email(
    http: &reqwest::Client,
    url: &str,
    token: &str,
    email: &str,
) -> Result<LunexEmailOutcome> {
    let response = http
        .patch(format!("{url}/api/account"))
        .bearer_auth(token)
        .json(&json!({ "email": email }))
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось изменить почту Lunex", e))?;
    let value: serde_json::Value = parse_response(response).await?;
    serde_json::from_value(value).map_err(|error| {
        AppError::new(
            "lunex_account",
            format!("Некорректный ответ сервера: {error}"),
        )
    })
}

pub async fn delete(
    http: &reqwest::Client,
    url: &str,
    token: &str,
    password: &str,
) -> Result<()> {    let response = http
        .delete(format!("{url}/api/account"))
        .bearer_auth(token)
        .json(&json!({ "password": password }))
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось удалить аккаунт Lunex", e))?;
    let _: serde_json::Value = parse_response(response).await?;
    Ok(())
}

pub async fn gallery(
    http: &reqwest::Client,
    url: &str,
    cursor: Option<&str>,
) -> Result<GalleryPage> {
    let mut request = http.get(format!("{url}/api/gallery"));
    if let Some(cursor) = cursor.filter(|value| !value.is_empty()) {
        request = request.query(&[("cursor", cursor)]);
    }
    let response = request
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось загрузить галерею Lunex", e))?;
    parse_response(response).await
}

pub async fn info(
    http: &reqwest::Client,
    url: &str,
    token: &str,
) -> Result<LunexAccountInfo> {
    let response = http
        .get(format!("{url}/api/account"))
        .bearer_auth(token)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось загрузить аккаунт Lunex", e))?;
    parse_response(response).await
}

pub async fn forgot_password(http: &reqwest::Client, url: &str, email: &str) -> Result<()> {
    let response = http
        .post(format!("{url}/api/account/password/forgot"))
        .json(&json!({ "email": email }))
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось запросить сброс пароля", e))?;
    let _: serde_json::Value = parse_response(response).await?;
    Ok(())
}

pub async fn resend_verification(
    http: &reqwest::Client,
    url: &str,
    token: &str,
) -> Result<()> {
    let response = http
        .post(format!("{url}/api/account/email/resend"))
        .bearer_auth(token)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось отправить письмо", e))?;
    let _: serde_json::Value = parse_response(response).await?;
    Ok(())
}
