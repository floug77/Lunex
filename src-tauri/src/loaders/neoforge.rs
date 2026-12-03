
use crate::error::{AppError, Result};
use crate::java::ensure_java;
use crate::loaders::forge::{compare_versions, find_installed_version, prepare_launcher_profiles, run_installer};
use crate::loaders::LoaderVersion;
use crate::minecraft::install::install_version;
use crate::minecraft::manifest::java_major_for_game;
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use crate::state::AppState;
use tauri::AppHandle;

const MAVEN: &str = "https://maven.neoforged.net/releases";

fn metadata_url(game_version: &str) -> String {
    if game_version == "1.20.1" {
        format!("{MAVEN}/net/neoforged/forge/maven-metadata.xml")
    } else {
        format!("{MAVEN}/net/neoforged/neoforge/maven-metadata.xml")
    }
}

fn version_prefix(game_version: &str) -> Option<String> {
    let mut parts = game_version.split('.');
    let _major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    let patch: u32 = parts
        .next()
        .map(|value| value.parse().unwrap_or(0))
        .unwrap_or(0);
    Some(format!("{minor}.{patch}."))
}

pub async fn list_versions(
    http: &reqwest::Client,
    game_version: &str,
) -> Result<Vec<LoaderVersion>> {
    let xml = http
        .get(metadata_url(game_version))
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось получить список версий NeoForge", e))?
        .text()
        .await?;
    let regex = regex::Regex::new(r"<version>([^<]+)</version>")
        .map_err(|e| AppError::msg(format!("Ошибка разбора: {e}")))?;
    let legacy = game_version == "1.20.1";
    let prefix = version_prefix(game_version);
    let mut result = Vec::new();
    for capture in regex.captures_iter(&xml) {
        let version = capture.get(1).map(|m| m.as_str()).unwrap_or_default();
        let matches = if legacy {
            version.starts_with(&format!("{game_version}-"))
        } else {
            prefix
                .as_ref()
                .map(|prefix| version.starts_with(prefix))
                .unwrap_or(false)
        };
        if !matches {
            continue;
        }
        let stable = !version.contains("beta");
        result.push(LoaderVersion {
            version: version.to_string(),
            stable,
            game_version: game_version.to_string(),
        });
    }
    result.sort_by(|a, b| compare_versions(&b.version, &a.version));
    result.dedup_by(|a, b| a.version == b.version);
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
pub async fn install(
    app: &AppHandle,
    state: &AppState,
    paths: &Paths,
    settings: &Settings,
    game_version: &str,
    loader_version: &str,
    game_dir: &std::path::Path,
) -> Result<String> {
    let legacy = game_version == "1.20.1";
    let url = if legacy {
        format!(
            "{MAVEN}/net/neoforged/forge/{loader_version}/forge-{loader_version}-installer.jar"
        )
    } else {
        format!(
            "{MAVEN}/net/neoforged/neoforge/{loader_version}/neoforge-{loader_version}-installer.jar"
        )
    };
    let installer = paths
        .temp()
        .join(format!("neoforge-{loader_version}-installer.jar"));
    let client = state.client();
    let cancel = tokio_util::sync::CancellationToken::new();
    crate::download::download_simple(&client, &url, &installer, None, &cancel)
        .await
        .map_err(|e| {
            AppError::new(
                "neoforge_download",
                format!("Не удалось скачать установщик NeoForge: {}", e.message),
            )
        })?;

    let java = ensure_java(
        app,
        &client,
        paths,
        settings,
        java_major_for_game(game_version),
        None,
    )
    .await?;
    prepare_launcher_profiles(paths)?;
    run_installer(
        app,
        &java,
        &installer,
        &paths.root,
        &format!("NeoForge {loader_version}"),
    )
    .await?;
    let _ = std::fs::remove_file(&installer);

    let version_id =
        find_installed_version(paths, game_version, loader_version, "neoforge").ok_or_else(|| {
            AppError::new(
                "neoforge_install",
                "NeoForge установился, но version JSON не найден",
            )
        })?;

    install_version(
        app,
        &client,
        &state.downloads,
        paths,
        settings,
        &version_id,
        Some(game_dir),
    )
    .await?;
    Ok(version_id)
}
