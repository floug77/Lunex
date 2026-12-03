
use crate::download::{download_many, DownloadFile, DownloadManager};
use crate::error::{AppError, Result};
use crate::minecraft::assets::{ensure_assets, ensure_logging_config};
use crate::minecraft::libraries::library_downloads;
use crate::minecraft::manifest::{fetch_manifest, resolve_version, ResolvedVersion};
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use std::path::Path;
use tauri::AppHandle;

pub async fn install_version(
    app: &AppHandle,
    http: &reqwest::Client,
    manager: &DownloadManager,
    paths: &Paths,
    settings: &Settings,
    version_id: &str,
    game_dir: Option<&Path>,
) -> Result<ResolvedVersion> {
    let manifest = fetch_manifest(http, paths).await.ok();
    let resolved = resolve_version(http, paths, version_id, manifest.as_ref()).await?;

    if let Some(downloads) = &resolved.downloads {
        if let Some(client) = &downloads.client {
            let jar = paths
                .versions()
                .join(&resolved.base_id)
                .join(format!("{}.jar", resolved.base_id));
            let mut file = DownloadFile::new(client.url.clone(), jar);
            file.sha1 = client.sha1.clone().filter(|s| !s.is_empty());
            file.size = client.size;
            file.label = Some(format!("client {}.jar", resolved.base_id));
            download_many(
                app,
                http,
                manager,
                vec![file],
                settings.download_threads as usize,
                settings.speed_limit_kbps,
                "Клиент Minecraft",
            )
            .await?;
        }
    }

    let libraries = library_downloads(&resolved, paths)?;
    if !libraries.is_empty() {
        download_many(
            app,
            http,
            manager,
            libraries,
            settings.download_threads as usize,
            settings.speed_limit_kbps,
            "Библиотеки",
        )
        .await?;
    }

    ensure_logging_config(app, http, manager, paths, &resolved, settings).await?;

    if let Some(game_dir) = game_dir {
        ensure_assets(
            app,
            http,
            manager,
            paths,
            &resolved,
            settings,
            game_dir,
        )
        .await?;
    }

    if resolved.main_class.trim().is_empty() {
        return Err(AppError::new(
            "version",
            "В описании версии отсутствует главный класс",
        ));
    }
    Ok(resolved)
}

pub fn client_jar_path(paths: &Paths, resolved: &ResolvedVersion) -> Result<std::path::PathBuf> {
    let jar = paths
        .versions()
        .join(&resolved.base_id)
        .join(format!("{}.jar", resolved.base_id));
    if jar.is_file() {
        Ok(jar)
    } else {
        Err(AppError::new(
            "client_missing",
            format!(
                "Клиент версии {} не найден. Запустите установку версии заново.",
                resolved.base_id
            ),
        ))
    }
}
