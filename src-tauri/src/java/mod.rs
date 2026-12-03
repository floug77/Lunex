
use crate::download::download_simple;
use crate::error::{AppError, Result};
use crate::minecraft::manifest::{java_major_for_game, ResolvedVersion};
use crate::state::paths::{find_java_in_dir, java_binary_name, Paths};
use crate::state::settings::Settings;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInfo {
    pub path: String,
    pub version: String,
    pub major: u32,
    pub vendor: String,
    pub arch: String,
}

impl JavaInfo {
    pub fn label(&self) -> String {
        format!("Java {} ({})", self.major, self.vendor)
    }
}

pub async fn detect_java(path: &Path) -> Option<JavaInfo> {
    if !path.is_file() {
        return None;
    }
    let mut command = tokio::process::Command::new(path);
    command.args(["-XshowSettings:properties", "-version"]);
    crate::process::hide_console(&mut command);
    let output = command.output().await.ok()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let mut version = String::new();
    let mut vendor = String::new();
    let mut arch = String::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("java.version = ") {
            version = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("java.vendor = ") {
            vendor = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("os.arch = ") {
            arch = value.trim().to_string();
        }
    }
    if version.is_empty() {
        if let Some(start) = text.find("version \"") {
            let rest = &text[start + 9..];
            if let Some(end) = rest.find('"') {
                version = rest[..end].to_string();
            }
        }
    }
    if version.is_empty() {
        return None;
    }
    let major = parse_major(&version)?;
    if vendor.is_empty() {
        vendor = text
            .lines()
            .next()
            .map(|line| line.trim().to_string())
            .unwrap_or_else(|| "Java".into());
    }
    if arch.is_empty() {
        arch = std::env::consts::ARCH.to_string();
    }
    Some(JavaInfo {
        path: path.to_string_lossy().to_string(),
        version,
        major,
        vendor,
        arch,
    })
}

pub fn parse_major(version: &str) -> Option<u32> {
    let cleaned = version.trim().trim_start_matches("1.");
    let first = cleaned.split(|c: char| !c.is_ascii_digit()).next()?;
    let value: u32 = first.parse().ok()?;
    if version.starts_with("1.") {
        Some(value)
    } else {
        Some(value)
    }
}

pub async fn list_java() -> Vec<JavaInfo> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let binary = java_binary_name();

    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        candidates.push(PathBuf::from(java_home).join("bin").join(binary));
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            candidates.push(dir.join(binary));
        }
    }

    #[cfg(windows)]
    {
        candidates.extend(windows_java_candidates());
    }

    #[cfg(target_os = "macos")]
    {
        let mut roots = vec![
            PathBuf::from("/Library/Java/JavaVirtualMachines"),
            PathBuf::from("/opt/homebrew/opt"),
            PathBuf::from("/usr/local/opt"),
        ];
        if let Some(home) = directories::BaseDirs::new() {
            roots.push(home.home_dir().join("Library/Java/JavaVirtualMachines"));
        }
        for root in roots {
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    candidates.push(path.join("Contents/Home/bin").join(binary));
                    candidates.push(path.join("bin").join(binary));
                }
            }
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let mut roots = vec![PathBuf::from("/usr/lib/jvm"), PathBuf::from("/usr/java"), PathBuf::from("/opt")];
        if let Some(home) = directories::BaseDirs::new() {
            roots.push(home.home_dir().join(".sdkman/candidates/java"));
            roots.push(home.home_dir().join(".jdks"));
        }
        for root in roots {
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    candidates.push(path.join("bin").join(binary));
                    candidates.push(path.join("jre/bin").join(binary));
                }
            }
        }
    }

    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for candidate in candidates {
        let Ok(canonical) = std::fs::canonicalize(&candidate) else {
            continue;
        };
        if !canonical.is_file() || !seen.insert(canonical.clone()) {
            continue;
        }
        if let Some(info) = detect_java(&canonical).await {
            result.push(info);
        }
    }
    result.sort_by(|a, b| b.major.cmp(&a.major).then(a.version.cmp(&b.version)));
    result
}

#[cfg(windows)]
fn windows_java_candidates() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let mut result = Vec::new();
    let keys = [
        "SOFTWARE\\JavaSoft\\JDK",
        "SOFTWARE\\JavaSoft\\Java Development Kit",
        "SOFTWARE\\JavaSoft\\Java Runtime Environment",
        "SOFTWARE\\Eclipse Adoptium\\JDK",
        "SOFTWARE\\Eclipse Adoptium\\JRE",
        "SOFTWARE\\Microsoft\\JDK",
        "SOFTWARE\\Azul Systems\\Zulu",
        "SOFTWARE\\Amazon Corretto",
        "SOFTWARE\\BellSoft\\LibericaJDK",
    ];
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        for path in keys {
            let Ok(root) = RegKey::predef(hive).open_subkey(path) else {
                continue;
            };
            for subkey in root.enum_keys().flatten() {
                if let Ok(key) = root.open_subkey(&subkey) {
                    for value_name in ["JavaHome", "Path", "InstallationPath"] {
                        if let Ok(home) = key.get_value::<String, _>(value_name) {
                            let candidate = PathBuf::from(home).join("bin").join(java_binary_name());
                            result.push(candidate);
                        }
                    }
                }
            }
        }
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    for env in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Ok(value) = std::env::var(env) {
            let base = PathBuf::from(value);
            for sub in [
                "Java",
                "Eclipse Adoptium",
                "Eclipse Foundation",
                "Microsoft",
                "Amazon Corretto",
                "Zulu",
                "BellSoft",
                "Programs\\Eclipse Adoptium",
                "Programs\\Microsoft",
                "Programs\\Java",
            ] {
                roots.push(base.join(sub));
            }
        }
    }
    for root in roots {
        collect_java_recursive(&root, 3, &mut result);
    }
    result
}

#[cfg(windows)]
fn collect_java_recursive(dir: &Path, depth: u32, result: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let direct = dir.join("bin").join(java_binary_name());
    if direct.is_file() {
        result.push(direct);
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_java_recursive(&path, depth - 1, result);
        }
    }
}

pub fn required_java(resolved: &ResolvedVersion, game_version: &str) -> u32 {
    resolved
        .java_version
        .as_ref()
        .map(|java| java.major_version)
        .unwrap_or_else(|| java_major_for_game(game_version))
}

fn is_compatible(found: u32, required: u32) -> bool {
    if required <= 8 {
        found == 8
    } else {
        found >= required
    }
}

pub async fn ensure_java(
    app: &AppHandle,
    http: &reqwest::Client,
    paths: &Paths,
    settings: &Settings,
    required: u32,
    custom_path: Option<&str>,
) -> Result<PathBuf> {
    if let Some(custom) = custom_path {
        if !custom.trim().is_empty() {
            let path = PathBuf::from(custom);
            if path.is_file() {
                return Ok(path);
            }
            return Err(AppError::new(
                "java_missing",
                format!("Указанная Java не найдена: {}", path.display()),
            ));
        }
    }

    let installed = list_java().await;
    if let Some(found) = installed.iter().find(|java| is_compatible(java.major, required)) {
        return Ok(PathBuf::from(&found.path));
    }

    let runtime_dir = paths.runtime().join("java").join(required.to_string());
    if let Some(java) = find_java_in_dir(&runtime_dir) {
        if let Some(info) = detect_java(&java).await {
            if is_compatible(info.major, required) {
                return Ok(java);
            }
        }
    }

    download_java(app, http, paths, settings, required).await
}

pub async fn download_java(
    app: &AppHandle,
    http: &reqwest::Client,
    paths: &Paths,
    settings: &Settings,
    major: u32,
) -> Result<PathBuf> {
    let os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "aarch64",
        "x86" => "x86",
        other => other,
    };
    let url = format!(
        "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse"
    );

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "java-download",
            "title": format!("Загрузка Java {major}"),
            "message": "Получение информации о сборке",
            "progress": 0.0
        }),
    );

    let response = http
        .get(&url)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось получить список сборок Java", e))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "java_download",
            format!("Adoptium API вернул HTTP {}", response.status()),
        ));
    }
    let releases: Vec<serde_json::Value> = response.json().await?;
    let release = releases
        .first()
        .ok_or_else(|| AppError::new("java_download", format!("Java {major} недоступна для скачивания")))?;
    let package = &release["binary"]["package"];
    let link = package["link"]
        .as_str()
        .ok_or_else(|| AppError::new("java_download", "Некорректный ответ Adoptium API"))?;
    let checksum = package["checksum"].as_str().map(|s| s.to_string());
    let file_name = package["name"]
        .as_str()
        .unwrap_or(if cfg!(windows) { "java.zip" } else { "java.tar.gz" });

    let download_dir = paths.runtime().join("downloads");
    std::fs::create_dir_all(&download_dir)?;
    let archive = download_dir.join(file_name);

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "java-download",
            "title": format!("Загрузка Java {major}"),
            "message": file_name,
            "progress": 0.05
        }),
    );

    let cancel = CancellationToken::new();
    download_simple(http, link, &archive, None, &cancel).await?;

    if let Some(expected) = checksum {
        use sha2::{Digest, Sha256};
        let bytes = std::fs::read(&archive)?;
        let actual = hex::encode(Sha256::digest(&bytes));
        if !actual.eq_ignore_ascii_case(&expected) {
            let _ = std::fs::remove_file(&archive);
            return Err(AppError::new(
                "sha256_mismatch",
                "Архив Java повреждён при загрузке, попробуйте снова",
            ));
        }
    }

    let target = paths.runtime().join("java").join(major.to_string());
    if target.exists() {
        let _ = std::fs::remove_dir_all(&target);
    }
    std::fs::create_dir_all(&target)?;

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "java-download",
            "title": format!("Установка Java {major}"),
            "message": "Распаковка архива",
            "progress": 0.6
        }),
    );

    let archive_clone = archive.clone();
    let target_clone = target.clone();
    tokio::task::spawn_blocking(move || extract_archive(&archive_clone, &target_clone))
        .await??;

    let java = find_java_in_dir(&target).ok_or_else(|| {
        AppError::new(
            "java_download",
            "Не удалось найти java в скачанном архиве",
        )
    })?;

    if let Some(info) = detect_java(&java).await {
        if !is_compatible(info.major, major) {
            return Err(AppError::new(
                "java_version",
                format!("Скачанная Java {} не подходит (нужна {major})", info.major),
            ));
        }
    }

    let _ = std::fs::remove_file(&archive);
    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "java-download",
            "title": format!("Java {major} готова"),
            "message": java.to_string_lossy(),
            "progress": 1.0
        }),
    );
    let _ = settings; 
    Ok(java)
}

fn extract_archive(archive: &Path, target: &Path) -> Result<()> {
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if name.ends_with(".zip") {
        let file = std::fs::File::open(archive)?;
        let mut zip = zip::ZipArchive::new(file)?;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index)?;
            let Some(path) = entry.enclosed_name() else {
                continue;
            };
            let dest = target.join(&*path);
            if entry.is_dir() {
                std::fs::create_dir_all(&dest)?;
                continue;
            }
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&dest)?;
            std::io::copy(&mut entry, &mut out)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Some(mode) = entry.unix_mode() {
                    let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(mode));
                }
            }
        }
    } else {
        let file = std::fs::File::open(archive)?;
        let decoder = flate2::read::GzDecoder::new(file);
        let mut tar = tar::Archive::new(decoder);
        tar.unpack(target)
            .map_err(|e| AppError::new("java_download", format!("Ошибка распаковки tar.gz: {e}")))?;
    }
    Ok(())
}
