
use crate::error::{AppError, Result};
use crate::java::ensure_java;
use crate::loaders::LoaderVersion;
use crate::minecraft::install::install_version;
use crate::minecraft::manifest::java_major_for_game;
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use crate::state::AppState;
use std::process::Stdio;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

pub const MAVEN: &str = "https://maven.minecraftforge.net";
const METADATA: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";

pub async fn list_versions(
    http: &reqwest::Client,
    game_version: &str,
) -> Result<Vec<LoaderVersion>> {
    let xml = http
        .get(METADATA)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось получить список версий Forge", e))?
        .text()
        .await?;
    let regex = regex::Regex::new(r"<version>([^<]+)</version>")
        .map_err(|e| AppError::msg(format!("Ошибка разбора: {e}")))?;
    let mut result = Vec::new();
    for capture in regex.captures_iter(&xml) {
        let full = capture.get(1).map(|m| m.as_str()).unwrap_or_default();
        let Some((mc, forge)) = full.split_once('-') else {
            continue;
        };
        if mc != game_version {
            continue;
        }
        if forge.split('.').count() < 2 {
            continue;
        }
        let stable = !forge.contains("beta") && !forge.contains("pre");
        result.push(LoaderVersion {
            version: forge.to_string(),
            stable,
            game_version: game_version.to_string(),
        });
    }
    result.sort_by(|a, b| compare_versions(&b.version, &a.version));
    result.dedup_by(|a, b| a.version == b.version);
    Ok(result)
}

pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |value: &str| -> Vec<u32> {
        value
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|part| part.parse::<u32>().ok())
            .collect()
    };
    let left = parse(a);
    let right = parse(b);
    for index in 0..left.len().max(right.len()) {
        let l = left.get(index).copied().unwrap_or(0);
        let r = right.get(index).copied().unwrap_or(0);
        if l != r {
            return l.cmp(&r);
        }
    }
    std::cmp::Ordering::Equal
}

pub fn installer_url(game_version: &str, loader_version: &str) -> Result<String> {
    let loader = crate::loaders::normalize_loader_version("forge", game_version, loader_version);
    if game_version.trim().is_empty()
        || loader.is_empty()
        || loader.contains(['/', '\\', ' ', '?', '#'])
    {
        return Err(AppError::new(
            "forge_version",
            "Некорректная версия Forge для установки",
        ));
    }
    Ok(format!(
        "{MAVEN}/net/minecraftforge/forge/{game_version}-{loader}/forge-{game_version}-{loader}-installer.jar"
    ))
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
    let client = state.client();
    let loader_version = crate::loaders::resolve_loader_version(
        &client,
        "forge",
        game_version,
        loader_version,
    )
    .await?;
    let url = installer_url(game_version, &loader_version)?;
    let installer = paths
        .temp()
        .join(format!("forge-{game_version}-{loader_version}-installer.jar"));
    let cancel = tokio_util::sync::CancellationToken::new();
    crate::download::download_simple(&client, &url, &installer, None, &cancel)
        .await
        .map_err(|e| {
            AppError::new(
                "forge_download",
                format!("Не удалось скачать установщик Forge: {}", e.log_line()),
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
        &format!("Forge {game_version}-{loader_version}"),
    )
    .await?;
    let _ = std::fs::remove_file(&installer);

    let version_id = find_installed_version(paths, game_version, &loader_version, "forge")
        .ok_or_else(|| {
            AppError::new(
                "forge_install",
                "Forge установился, но version JSON не найден. Проверьте папку versions.",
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

pub fn prepare_launcher_profiles(paths: &Paths) -> Result<()> {
    let file = paths.root.join("launcher_profiles.json");
    if file.exists() {
        return Ok(());
    }
    let content = serde_json::json!({
        "profiles": {},
        "settings": {
            "enableSnapshots": false,
            "keepLauncherOpen": false,
            "showGameLog": false
        },
        "version": 3
    });
    std::fs::write(&file, serde_json::to_string_pretty(&content)?)?;
    Ok(())
}

pub async fn run_installer(
    app: &AppHandle,
    java: &std::path::Path,
    installer: &std::path::Path,
    root: &std::path::Path,
    label: &str,
) -> Result<()> {
    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "loader-install",
            "title": label,
            "message": "Запуск установщика (это может занять несколько минут)",
            "progress": 0.1
        }),
    );

    let mut command = tokio::process::Command::new(java);
    command
        .arg("-jar")
        .arg(installer)
        .arg("--installClient")
        .arg(root)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::process::hide_console(&mut command);

    let mut child = command.spawn().map_err(|e| {
        AppError::new(
            "forge_install",
            format!("Не удалось запустить установщик Java: {e}"),
        )
    })?;

    let log_path = root.join("logs").join(format!(
        "installer-{}.log",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let log_file = std::sync::Arc::new(tokio::sync::Mutex::new(
        tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .await
            .ok(),
    ));

    let mut readers = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        readers.push(spawn_installer_reader(
            app.clone(),
            stdout,
            log_file.clone(),
            label.to_string(),
        ));
    }
    if let Some(stderr) = child.stderr.take() {
        readers.push(spawn_installer_reader(
            app.clone(),
            stderr,
            log_file.clone(),
            label.to_string(),
        ));
    }

    let status = match tokio::time::timeout(Duration::from_secs(1800), child.wait()).await {
        Ok(result) => result?,
        Err(_) => {
            let _ = child.start_kill();
            return Err(AppError::new(
                "forge_timeout",
                "Установка загрузчика заняла больше 30 минут и была остановлена",
            ));
        }
    };
    for reader in readers {
        let _ = reader.await;
    }

    if !status.success() {
        let tail = crate::logs::read_last_lines(&log_path, 40)
            .map(|lines| lines.join("\n"))
            .unwrap_or_default();
        return Err(AppError::new(
            "forge_install",
            format!(
                "Установщик завершился с кодом {:?}. Последние строки:\n{tail}",
                status.code()
            ),
        ));
    }

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "loader-install",
            "title": label,
            "message": "Установка завершена",
            "progress": 1.0
        }),
    );
    Ok(())
}

fn spawn_installer_reader<R>(
    app: AppHandle,
    stream: R,
    log_file: std::sync::Arc<tokio::sync::Mutex<Option<tokio::fs::File>>>,
    label: String,
) -> tokio::task::JoinHandle<()>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(file) = log_file.lock().await.as_mut() {
                let _ = file.write_all(format!("{line}\n").as_bytes()).await;
            }
            let _ = app.emit(
                "task:progress",
                serde_json::json!({
                    "id": "loader-install",
                    "title": label,
                    "message": line,
                    "progress": 0.5
                }),
            );
        }
    })
}

pub fn find_installed_version(
    paths: &Paths,
    game_version: &str,
    loader_version: &str,
    marker: &str,
) -> Option<String> {
    let versions_dir = paths.versions();
    let entries = std::fs::read_dir(&versions_dir).ok()?;
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().to_string();
        if !id.contains(loader_version) || !id.to_lowercase().contains(marker) {
            continue;
        }
        let json_path = dir.join(format!("{id}.json"));
        let Ok(raw) = std::fs::read_to_string(&json_path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        if value["inheritsFrom"].as_str() == Some(game_version) {
            return Some(id);
        }
    }
    let entries = std::fs::read_dir(&versions_dir).ok()?;
    for entry in entries.flatten() {
        let id = entry.file_name().to_string_lossy().to_string();
        let json_path = entry.path().join(format!("{id}.json"));
        let Ok(raw) = std::fs::read_to_string(&json_path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        if value["inheritsFrom"].as_str() == Some(game_version)
            && id.to_lowercase().contains(marker)
            && (id.contains(loader_version) || loader_version.is_empty())
        {
            return Some(id);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_installer_url_for_valid_version() {
        let url = installer_url("1.16.5", "36.2.42").unwrap();
        assert_eq!(
            url,
            "https://maven.minecraftforge.net/net/minecraftforge/forge/1.16.5-36.2.42/forge-1.16.5-36.2.42-installer.jar"
        );
    }

    #[test]
    fn strips_game_prefix_from_installer_version() {
        let url = installer_url("1.16.5", "1.16.5-36.2.42").unwrap();
        assert!(url.contains("/1.16.5-36.2.42/forge-1.16.5-36.2.42-installer.jar"));
    }

    #[test]
    fn rejects_empty_loader_version_in_url() {
        assert!(installer_url("1.16.5", "").is_err());
        assert!(installer_url("1.16.5", "   ").is_err());
    }
}
