
use crate::download::{download_many, DownloadFile, DownloadManager};
use crate::error::{AppError, Result};
use crate::minecraft::manifest::ResolvedVersion;
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndex {
    #[serde(default)]
    pub objects: HashMap<String, AssetObject>,
    #[serde(rename = "virtual", default)]
    pub is_virtual: bool,
    #[serde(rename = "map_to_resources", default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

pub async fn ensure_assets(
    app: &AppHandle,
    http: &reqwest::Client,
    manager: &DownloadManager,
    paths: &Paths,
    resolved: &ResolvedVersion,
    settings: &Settings,
    game_dir: &Path,
) -> Result<()> {
    let Some(index_ref) = &resolved.asset_index else {
        return Ok(());
    };
    let index_file = paths.assets_indexes().join(format!("{}.json", index_ref.id));
    let mut index_download = DownloadFile::new(index_ref.url.clone(), index_file.clone());
    index_download.sha1 = index_ref.sha1.clone().filter(|s| !s.is_empty());
    index_download.size = index_ref.size;
    index_download.label = Some(format!("asset index {}", index_ref.id));

    download_many(
        app,
        http,
        manager,
        vec![index_download],
        settings.download_threads as usize,
        settings.speed_limit_kbps,
        "Индекс ресурсов",
    )
    .await?;

    let raw = std::fs::read_to_string(&index_file)
        .map_err(|e| AppError::io("Не удалось прочитать индекс ресурсов", e))?;
    let index: AssetIndex = serde_json::from_str(&raw)?;

    let mut missing = Vec::new();
    for (name, object) in &index.objects {
        let dest = object_path(paths, &object.hash);
        let valid = std::fs::metadata(&dest)
            .map(|meta| meta.len() == object.size)
            .unwrap_or(false);
        if valid {
            continue;
        }
        let mut file = DownloadFile::new(
            format!("{RESOURCES_URL}/{}/{}", &object.hash[..2], object.hash),
            dest,
        );
        file.sha1 = Some(object.hash.clone());
        file.size = Some(object.size);
        file.label = Some(name.clone());
        missing.push(file);
    }

    if !missing.is_empty() {
        let total: u64 = missing.iter().filter_map(|f| f.size).sum();
        tracing::info!(
            "Ресурсы {}: нужно скачать {} файлов ({:.1} МБ)",
            index_ref.id,
            missing.len(),
            total as f64 / 1_048_576.0
        );
        download_many(
            app,
            http,
            manager,
            missing,
            settings.download_threads as usize,
            settings.speed_limit_kbps,
            "Ресурсы Minecraft",
        )
        .await?;
    }

    if index.is_virtual {
        let target = paths.assets().join("virtual").join(&index_ref.id);
        copy_assets(&index, paths, &target)?;
    }
    if index.map_to_resources {
        let target = game_dir.join("resources");
        copy_assets(&index, paths, &target)?;
    }
    Ok(())
}

fn copy_assets(index: &AssetIndex, paths: &Paths, target: &Path) -> Result<()> {
    for (name, object) in &index.objects {
        let source = object_path(paths, &object.hash);
        let dest = paths.safe_join(target, name)?;
        if dest.is_file() {
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let _ = std::fs::copy(&source, &dest);
    }
    Ok(())
}

pub fn object_path(paths: &Paths, hash: &str) -> PathBuf {
    let prefix = if hash.len() >= 2 { &hash[..2] } else { "00" };
    paths.assets_objects().join(prefix).join(hash)
}

pub async fn ensure_logging_config(
    app: &AppHandle,
    http: &reqwest::Client,
    manager: &DownloadManager,
    paths: &Paths,
    resolved: &ResolvedVersion,
    settings: &Settings,
) -> Result<Option<PathBuf>> {
    let Some(logging) = &resolved.logging else {
        return Ok(None);
    };
    let Some(client) = &logging.client else {
        return Ok(None);
    };
    let dest = paths
        .assets()
        .join("log_configs")
        .join(format!("{}.xml", client.file.id));
    let mut file = DownloadFile::new(client.file.url.clone(), dest.clone());
    file.sha1 = client.file.sha1.clone().filter(|s| !s.is_empty());
    file.size = client.file.size;
    file.label = Some(format!("log4j {}", client.file.id));
    download_many(
        app,
        http,
        manager,
        vec![file],
        settings.download_threads as usize,
        settings.speed_limit_kbps,
        "Конфигурация логирования",
    )
    .await?;
    Ok(Some(dest))
}

const RESOURCES_URL: &str = crate::minecraft::manifest::RESOURCES_URL;
