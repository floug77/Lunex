use crate::error::{AppError, Result};
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Default public skin service. Can be overridden in settings (`skinServiceUrl`).
pub const DEFAULT_SKIN_SERVICE: &str = "https://lunex-skins.floug77.workers.dev";

const AUTHLIB_VERSION: &str = "1.2.8";
const AUTHLIB_URL: &str =
    "https://github.com/yushijinhun/authlib-injector/releases/download/v1.2.8/authlib-injector-1.2.8.jar";
const AUTHLIB_SHA256: &str = "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10";

/// Returns the configured skin service URL, falling back to the public one.
pub fn service_url(settings: &Settings) -> Option<String> {
    let raw = if settings.skin_service_url.trim().is_empty() {
        DEFAULT_SKIN_SERVICE
    } else {
        settings.skin_service_url.trim()
    };
    let trimmed = raw.trim_end_matches('/');
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn agent_path(paths: &Paths) -> PathBuf {
    paths
        .root
        .join("runtime")
        .join(format!("authlib-injector-{AUTHLIB_VERSION}.jar"))
}

/// Downloads authlib-injector once and verifies its SHA-256.
pub async fn ensure_agent(http: &reqwest::Client, paths: &Paths) -> Result<PathBuf> {
    let path = agent_path(paths);
    if let Ok(bytes) = tokio::fs::read(&path).await {
        if sha256_hex(&bytes).eq_ignore_ascii_case(AUTHLIB_SHA256) {
            return Ok(path);
        }
    }

    let parent = path
        .parent()
        .ok_or_else(|| AppError::msg("Некорректный путь к authlib-injector"))?;
    tokio::fs::create_dir_all(parent)
        .await
        .map_err(|e| AppError::io("Не удалось создать папку runtime", e))?;

    tracing::info!("Скачивание authlib-injector {AUTHLIB_VERSION}");
    let response = http
        .get(AUTHLIB_URL)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось скачать authlib-injector", e))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "authlib_download",
            format!("authlib-injector: HTTP {}", response.status()),
        ));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| AppError::http("Не удалось прочитать authlib-injector", e))?;
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(AUTHLIB_SHA256) {
        return Err(AppError::new(
            "authlib_checksum",
            "Контрольная сумма authlib-injector не совпала — скачивание отменено.",
        ));
    }

    let temp = path.with_extension("jar.part");
    tokio::fs::write(&temp, &bytes)
        .await
        .map_err(|e| AppError::io("Не удалось сохранить authlib-injector", e))?;
    let _ = tokio::fs::remove_file(&path).await;
    tokio::fs::rename(&temp, &path)
        .await
        .map_err(|e| AppError::io("Не удалось установить authlib-injector", e))?;
    Ok(path)
}

/// Quick health check so a dead skin service never blocks the game launch.
pub async fn is_reachable(http: &reqwest::Client, url: &str) -> bool {
    match http
        .get(format!("{url}/health"))
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
    {
        Ok(response) => response.status().is_success(),
        Err(_) => false,
    }
}

fn token_path(paths: &Paths, username: &str) -> PathBuf {
    paths
        .root
        .join("skins")
        .join("tokens")
        .join(format!("{}.token", username.to_ascii_lowercase()))
}

/// Per-install publication token. The server stores only its SHA-256 and uses it
/// to prevent one player from overwriting another player's skin.
pub fn token_for(paths: &Paths, username: &str) -> Result<String> {
    let path = token_path(paths, username);
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let trimmed = existing.trim();
        if trimmed.len() >= 32 {
            return Ok(trimmed.to_string());
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::io("Не удалось создать папку токенов скинов", e))?;
    }
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    std::fs::write(&path, &token)
        .map_err(|e| AppError::io("Не удалось сохранить токен скина", e))?;
    Ok(token)
}

fn marker_path(paths: &Paths, username: &str) -> PathBuf {
    paths
        .root
        .join("skins")
        .join("published")
        .join(format!("{}.sha256", username.to_ascii_lowercase()))
}

/// Publishes the skin to the Lunex service and records the published hash.
pub async fn publish_offline(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
    uuid: &str,
    model: &str,
    bytes: &[u8],
) -> Result<()> {
    use base64::Engine;

    let token = token_for(paths, username)?;
    let payload = serde_json::json!({
        "name": username,
        "uuid": uuid,
        "model": if model == "slim" { "slim" } else { "default" },
        "token": token,
        "image": base64::engine::general_purpose::STANDARD.encode(bytes),
    });
    let response = http
        .post(format!("{url}/api/skin"))
        .json(&payload)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось опубликовать скин в Lunex Skins", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let message = response
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|value| value["errorMessage"].as_str().map(str::to_string))
            .unwrap_or_else(|| format!("Lunex Skins: HTTP {status}"));
        return Err(AppError::new("skin_publish", message));
    }

    let marker = marker_path(paths, username);
    if let Some(parent) = marker.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(marker, sha256_hex(bytes));
    Ok(())
}

/// Removes the published nickname from the service and forgets the local
/// "already published" marker. Safe to call when nothing was published.
pub async fn unpublish_offline(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
) -> Result<()> {
    let token = token_for(paths, username)?;
    let response = http
        .delete(format!("{url}/api/skin"))
        .json(&serde_json::json!({ "name": username, "token": token }))
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось убрать скин из Lunex Skins", e))?;
    if !response.status().is_success() {
        let status = response.status();
        let message = response
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|value| value["errorMessage"].as_str().map(str::to_string))
            .unwrap_or_else(|| format!("Lunex Skins: HTTP {status}"));
        return Err(AppError::new("skin_unpublish", message));
    }
    let _ = std::fs::remove_file(marker_path(paths, username));
    Ok(())
}

/// Publishes the local skin at most once per content hash.
pub async fn ensure_published(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
    uuid: &str,
    model: &str,
    skin_file: &Path,
) -> Result<bool> {
    let bytes = match std::fs::read(skin_file) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(false),
    };
    let hash = sha256_hex(&bytes);
    let marker = marker_path(paths, username);
    if let Ok(existing) = std::fs::read_to_string(&marker) {
        if existing.trim().eq_ignore_ascii_case(&hash) {
            return Ok(false);
        }
    }
    publish_offline(http, paths, url, username, uuid, model, &bytes).await?;
    Ok(true)
}

/// True when the local skin content matches the last successfully published hash.
pub fn is_published(paths: &Paths, username: &str, bytes: &[u8]) -> bool {
    std::fs::read_to_string(marker_path(paths, username))
        .ok()
        .map(|value| value.trim().eq_ignore_ascii_case(&sha256_hex(bytes)))
        .unwrap_or(false)
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
