
use crate::error::{AppError, Result};
use crate::loaders::LoaderVersion;
use crate::minecraft::install::install_version;
use crate::minecraft::manifest::{write_version_json, VersionJson};
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use crate::state::AppState;

const META_URL: &str = "https://meta.quiltmc.org/v3";

pub async fn list_versions(
    http: &reqwest::Client,
    game_version: &str,
) -> Result<Vec<LoaderVersion>> {
    let url = format!("{META_URL}/versions/loader/{game_version}");
    let response = http.get(&url).send().await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "quilt",
            format!("Quilt не знает версию {game_version} (HTTP {})", response.status()),
        ));
    }
    let value: serde_json::Value = response.json().await?;
    let mut result = Vec::new();
    if let Some(items) = value.as_array() {
        for item in items {
            let version = item["loader"]["version"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if version.is_empty() {
                continue;
            }
            let stable = item["loader"]["version"]
                .as_str()
                .map(|v| !v.contains("-beta") && !v.contains("-pre"))
                .unwrap_or(true);
            result.push(LoaderVersion {
                version,
                stable,
                game_version: game_version.to_string(),
            });
        }
    }
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
pub async fn install(
    app: &tauri::AppHandle,
    state: &AppState,
    paths: &Paths,
    settings: &Settings,
    game_version: &str,
    loader_version: &str,
    game_dir: &std::path::Path,
) -> Result<String> {
    let url = format!("{META_URL}/versions/loader/{game_version}/{loader_version}/profile/json");
    let response = state
        .client()
        .get(&url)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось получить профиль Quilt", e))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "quilt",
            format!(
                "Quilt loader {loader_version} недоступен для {game_version} (HTTP {})",
                response.status()
            ),
        ));
    }
    let bytes = response.bytes().await?;
    let mut version_json: VersionJson = serde_json::from_slice(&bytes)
        .map_err(|e| AppError::new("quilt", format!("Некорректный профиль Quilt: {e}")))?;
    if version_json.id.trim().is_empty() {
        version_json.id = format!("quilt-loader-{loader_version}-{game_version}");
    }
    let version_id = version_json.id.clone();
    write_version_json(paths, &version_json)?;

    install_version(
        app,
        &state.client(),
        &state.downloads,
        paths,
        settings,
        &version_id,
        Some(game_dir),
    )
    .await?;
    Ok(version_id)
}
