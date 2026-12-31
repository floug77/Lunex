
pub mod fabric;
pub mod forge;
pub mod neoforge;
pub mod quilt;

use crate::error::{AppError, Result};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
    pub game_version: String,
}

pub async fn list_loader_versions(
    http: &reqwest::Client,
    kind: &str,
    game_version: &str,
) -> Result<Vec<LoaderVersion>> {
    match kind {
        "fabric" => fabric::list_versions(http, game_version).await,
        "quilt" => quilt::list_versions(http, game_version).await,
        "forge" => forge::list_versions(http, game_version).await,
        "neoforge" => neoforge::list_versions(http, game_version).await,
        "vanilla" | "" => Ok(Vec::new()),
        other => Err(AppError::new(
            "loader",
            format!("Неизвестный загрузчик: {other}"),
        )),
    }
}

pub fn normalize_loader_version(kind: &str, game_version: &str, value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if kind == "forge" {
        let prefix = format!("{game_version}-");
        if let Some(rest) = trimmed.strip_prefix(&prefix) {
            return rest.to_string();
        }
    }
    trimmed.to_string()
}

pub async fn resolve_loader_version(
    http: &reqwest::Client,
    kind: &str,
    game_version: &str,
    requested: &str,
) -> Result<String> {
    let normalized = normalize_loader_version(kind, game_version, requested);
    if !normalized.is_empty() {
        return Ok(normalized);
    }
    if matches!(kind, "vanilla" | "") {
        return Ok(String::new());
    }
    let versions = list_loader_versions(http, kind, game_version).await?;
    versions
        .iter()
        .find(|item| item.stable)
        .or_else(|| versions.first())
        .map(|item| item.version.clone())
        .ok_or_else(|| {
            AppError::new(
                "loader_version",
                format!(
                    "Не найдена подходящая версия загрузчика {kind} для Minecraft {game_version}"
                ),
            )
        })
}

#[allow(clippy::too_many_arguments)]
pub async fn install_loader(
    app: &tauri::AppHandle,
    state: &crate::state::AppState,
    paths: &crate::state::paths::Paths,
    settings: &crate::state::settings::Settings,
    kind: &str,
    game_version: &str,
    loader_version: &str,
    game_dir: &std::path::Path,
) -> Result<String> {
    match kind {
        "vanilla" | "" => Ok(game_version.to_string()),
        _ => {
            let resolved = resolve_loader_version(
                &state.client(),
                kind,
                game_version,
                loader_version,
            )
            .await?;
            match kind {
                "fabric" => {
                    fabric::install(app, state, paths, settings, game_version, &resolved, game_dir)
                        .await
                }
                "quilt" => {
                    quilt::install(app, state, paths, settings, game_version, &resolved, game_dir)
                        .await
                }
                "forge" => {
                    forge::install(app, state, paths, settings, game_version, &resolved, game_dir)
                        .await
                }
                "neoforge" => {
                    neoforge::install(
                        app,
                        state,
                        paths,
                        settings,
                        game_version,
                        &resolved,
                        game_dir,
                    )
                    .await
                }
                other => Err(AppError::new(
                    "loader",
                    format!("Установка загрузчика {other} не поддерживается"),
                )),
            }
        }
    }
}
