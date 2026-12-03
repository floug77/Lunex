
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
        "fabric" => fabric::install(app, state, paths, settings, game_version, loader_version, game_dir).await,
        "quilt" => quilt::install(app, state, paths, settings, game_version, loader_version, game_dir).await,
        "forge" => forge::install(app, state, paths, settings, game_version, loader_version, game_dir).await,
        "neoforge" => neoforge::install(app, state, paths, settings, game_version, loader_version, game_dir).await,
        other => Err(AppError::new(
            "loader",
            format!("Установка загрузчика {other} не поддерживается"),
        )),
    }
}
