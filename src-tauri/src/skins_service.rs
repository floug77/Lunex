use crate::error::{AppError, Result};
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Default public skin service. Can be overridden in settings (`skinServiceUrl`).
pub const DEFAULT_SKIN_SERVICE: &str = "https://lunex-skins.floug77.workers.dev";

/// Cloudflare answers HTTPS on these ports too. Some providers block
/// `*.workers.dev:443`, so the launcher probes them as a fallback.
const FALLBACK_PORTS: [u16; 5] = [2053, 2083, 2087, 2096, 8443];
const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const RESOLVE_TTL: Duration = Duration::from_secs(5 * 60);

struct ResolvedEndpoint {
    base: String,
    url: String,
    checked_at: Instant,
}

static RESOLVED: Lazy<Mutex<Option<ResolvedEndpoint>>> = Lazy::new(|| Mutex::new(None));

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

fn fallback_url(base: &str, port: u16) -> Option<String> {
    let mut url = reqwest::Url::parse(base).ok()?;
    if url.scheme() != "https" || url.port().is_some() {
        return None;
    }
    url.set_port(Some(port)).ok()?;
    Some(url.as_str().trim_end_matches('/').to_string())
}

/// Expands a configured base URL into candidates. A base saved with a
/// Cloudflare fallback port (for example `:8443`) is normalized back to the
/// default HTTPS origin, so a blocked port can fall back to the others.
fn candidate_urls(base: &str) -> Vec<String> {
    if let Ok(url) = reqwest::Url::parse(base) {
        if url.scheme() == "https" {
            if let Some(port) = url.port() {
                if FALLBACK_PORTS.contains(&port) {
                    let mut clean = url.clone();
                    let _ = clean.set_port(None);
                    let mut candidates = vec![
                        clean.as_str().trim_end_matches('/').to_string(),
                    ];
                    for fallback in FALLBACK_PORTS {
                        if let Some(candidate) = fallback_url(clean.as_str(), fallback) {
                            if !candidates.contains(&candidate) {
                                candidates.push(candidate);
                            }
                        }
                    }
                    return candidates;
                }
            }
        }
    }
    let mut candidates = vec![base.to_string()];
    for port in FALLBACK_PORTS {
        if let Some(url) = fallback_url(base, port) {
            if !candidates.contains(&url) {
                candidates.push(url);
            }
        }
    }
    candidates
}

async fn probe(http: &reqwest::Client, url: String) -> bool {
    // Any HTTP answer means the host is reachable; a custom service may not
    // implement /health, so a 404 still proves that TCP and TLS work.
    http.get(format!("{url}/health"))
        .timeout(PROBE_TIMEOUT)
        .send()
        .await
        .is_ok()
}

/// Picks a reachable endpoint for the skin service.
///
/// The configured host is tried on 443 and on Cloudflare's alternative HTTPS
/// ports at the same time, so a blocked port does not turn into a long network
/// timeout. The winner is cached in memory for a few minutes.
pub async fn resolve(http: &reqwest::Client, settings: &Settings) -> Option<String> {
    let base = service_url(settings).unwrap_or_else(|| DEFAULT_SKIN_SERVICE.to_string());
    {
        let cached = RESOLVED.lock();
        if let Some(entry) = cached.as_ref() {
            if entry.base == base && entry.checked_at.elapsed() < RESOLVE_TTL {
                return Some(entry.url.clone());
            }
        }
    }

    let candidates = candidate_urls(&base);

    use futures::StreamExt;
    let mut pending = futures::stream::FuturesUnordered::new();
    for url in candidates {
        pending.push(async move {
            let reachable = probe(http, url.clone()).await;
            (url, reachable)
        });
    }

    let mut resolved: Option<String> = None;
    while let Some((url, reachable)) = pending.next().await {
        if reachable {
            resolved = Some(url);
            break;
        }
    }
    if let Some(url) = resolved.as_ref() {
        if url != &base {
            tracing::info!("Сервис Lunex доступен через {url}");
        }
        *RESOLVED.lock() = Some(ResolvedEndpoint {
            base,
            url: url.clone(),
            checked_at: Instant::now(),
        });
    }
    resolved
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
    model: &str,
    bytes: &[u8],
    session: &str,
) -> Result<()> {
    let payload = skin_payload(username, model, bytes);
    let response = http
        .post(format!("{url}/api/skin"))
        .bearer_auth(session)
        .json(&payload)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось опубликовать скин в Lunex Skins", e))?;
    finish_publish(response, paths, username, bytes).await
}

/// Publishes an offline nickname without a Lunex registration.
pub async fn publish_offline_anonymous(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
    model: &str,
    bytes: &[u8],
) -> Result<()> {
    let payload = skin_payload(username, model, bytes);
    let response = http
        .post(format!("{url}/api/skin/offline"))
        .json(&payload)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось опубликовать скин в Lunex Skins", e))?;
    finish_publish(response, paths, username, bytes).await
}

fn skin_payload(username: &str, model: &str, bytes: &[u8]) -> serde_json::Value {
    use base64::Engine;

    serde_json::json!({
        "name": username,
        "model": if model == "slim" { "slim" } else { "default" },
        "image": base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

async fn finish_publish(
    response: reqwest::Response,
    paths: &Paths,
    username: &str,
    bytes: &[u8],
) -> Result<()> {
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

/// Publishes with the account session when present, otherwise anonymously.
pub async fn publish_offline_auto(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
    model: &str,
    bytes: &[u8],
    session: Option<&str>,
) -> Result<()> {
    match session {
        Some(session) => {
            publish_offline(http, paths, url, username, model, bytes, session).await
        }
        None => publish_offline_anonymous(http, paths, url, username, model, bytes).await,
    }
}

/// Removes the published nickname from the service and forgets the local
/// "already published" marker. Safe to call when nothing was published.
pub async fn unpublish_offline(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
    session: &str,
) -> Result<()> {
    let response = http
        .delete(format!("{url}/api/skin"))
        .bearer_auth(session)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось убрать скин из Lunex Skins", e))?;
    finish_unpublish(response, paths, username).await
}

/// Removes an anonymously published offline skin.
pub async fn unpublish_offline_anonymous(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
) -> Result<()> {
    let response = http
        .delete(format!("{url}/api/skin/offline"))
        .query(&[("name", username)])
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось убрать скин из Lunex Skins", e))?;
    finish_unpublish(response, paths, username).await
}

async fn finish_unpublish(
    response: reqwest::Response,
    paths: &Paths,
    username: &str,
) -> Result<()> {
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

/// Removes with the account session when present, otherwise anonymously.
pub async fn unpublish_offline_auto(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
    session: Option<&str>,
) -> Result<()> {
    match session {
        Some(session) => unpublish_offline(http, paths, url, username, session).await,
        None => unpublish_offline_anonymous(http, paths, url, username).await,
    }
}

/// Publishes the local skin at most once per content hash.
pub async fn ensure_published(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    username: &str,
    model: &str,
    skin_file: &Path,
    session: Option<&str>,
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
    publish_offline_auto(http, paths, url, username, model, &bytes, session).await?;
    Ok(true)
}

/// Forgets the last published hash, so the next launch republishes the skin.
pub fn forget_published(paths: &Paths, username: &str) {
    let _ = std::fs::remove_file(marker_path(paths, username));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_ports_normalize_explicit_fallback_base() {
        let candidates =
            candidate_urls("https://lunex-skins.floug77.workers.dev:8443");
        assert_eq!(
            candidates.first().map(String::as_str),
            Some("https://lunex-skins.floug77.workers.dev")
        );
        for port in FALLBACK_PORTS {
            let expected = format!(
                "https://lunex-skins.floug77.workers.dev:{port}"
            );
            assert!(candidates.contains(&expected), "missing {expected}");
        }
    }

    #[test]
    fn plain_base_keeps_default_origin_and_adds_fallbacks() {
        let candidates = candidate_urls("https://lunex-skins.floug77.workers.dev");
        assert_eq!(candidates.first().map(String::as_str), Some("https://lunex-skins.floug77.workers.dev"));
        assert!(candidates.len() >= 2);
    }
}
