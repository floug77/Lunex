
use crate::error::{AppError, Result};
use crate::state::paths::Paths;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net";
pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub time: String,
    pub release_time: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub compliance_level: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadInfo {
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<DownloadInfo>,
    #[serde(default)]
    pub server: Option<DownloadInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    #[serde(default)]
    pub component: Option<String>,
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingFile {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingClient {
    pub argument: Option<String>,
    pub file: LoggingFile,
    #[serde(rename = "type")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logging {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(rename = "mainClass", default)]
    pub main_class: Option<String>,
    #[serde(rename = "inheritsFrom", default)]
    pub inherits_from: Option<String>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(rename = "assetIndex", default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(rename = "javaVersion", default)]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(rename = "minecraftArguments", default)]
    pub minecraft_arguments: Option<String>,
    #[serde(rename = "releaseTime", default)]
    pub release_time: Option<String>,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(rename = "minimumLauncherVersion", default)]
    pub minimum_launcher_version: Option<i32>,
    #[serde(rename = "complianceLevel", default)]
    pub compliance_level: Option<i32>,
    #[serde(default)]
    pub logging: Option<Logging>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<ArgumentValue>,
    #[serde(default)]
    pub jvm: Vec<ArgumentValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgumentValue {
    Plain(String),
    Conditional {
        rules: Vec<Rule>,
        value: OneOrMany,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub fn into_vec(self) -> Vec<String> {
        match self {
            OneOrMany::One(value) => vec![value],
            OneOrMany::Many(values) => values,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub extract: Option<Extract>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedVersion {
    pub id: String,
    pub base_id: String,
    pub main_class: String,
    pub libraries: Vec<Library>,
    pub arguments: Arguments,
    pub minecraft_arguments: Option<String>,
    pub asset_index: Option<AssetIndexRef>,
    pub assets: String,
    pub downloads: Option<VersionDownloads>,
    pub java_version: Option<JavaVersion>,
    pub logging: Option<Logging>,
    pub release_time: Option<String>,
}

pub fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

pub fn os_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "x86" => "x86",
        "aarch64" => "arm64",
        "arm" => "arm32",
        other => other,
    }
}

pub fn rules_allow(rules: &[Rule], features: &HashMap<String, bool>) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        let mut matches = true;
        if let Some(os) = &rule.os {
            if let Some(name) = &os.name {
                if name != os_name() {
                    matches = false;
                }
            }
            if let Some(arch) = &os.arch {
                if arch != os_arch() {
                    matches = false;
                }
            }
            if let Some(version) = &os.version {
                if let Ok(regex) = regex::Regex::new(version) {
                    let os_version = os_version_string();
                    if !regex.is_match(&os_version) {
                        matches = false;
                    }
                }
            }
        }
        if let Some(rule_features) = &rule.features {
            for (key, expected) in rule_features {
                let actual = features.get(key).copied().unwrap_or(false);
                if actual != *expected {
                    matches = false;
                    break;
                }
            }
        }
        if matches {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

fn os_version_string() -> String {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion") {
            if let Ok(version) = key.get_value::<String, _>("CurrentBuild") {
                return version;
            }
        }
        "10.0".into()
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|| "10.15".into())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "6.0".into()
    }
}

pub fn library_allowed(library: &Library) -> bool {
    match &library.rules {
        None => true,
        Some(rules) => rules_allow(rules, &HashMap::new()),
    }
}

pub fn maven_to_path(name: &str) -> Result<PathBuf> {
    let (coords, extension) = match name.split_once('@') {
        Some((coords, ext)) => (coords, ext.to_string()),
        None => (name, "jar".to_string()),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 {
        return Err(AppError::new(
            "library",
            format!("Некорректное имя библиотеки: {name}"),
        ));
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).copied();
    let file_name = match classifier {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.{extension}"),
        None => format!("{artifact}-{version}.{extension}"),
    };
    Ok(PathBuf::from(group)
        .join(artifact)
        .join(version)
        .join(file_name))
}

pub fn library_artifact_url(library: &Library, path: &Path) -> Option<String> {
    if let Some(downloads) = &library.downloads {
        if let Some(artifact) = &downloads.artifact {
            return Some(artifact.url.clone());
        }
    }
    let base = library.url.clone().unwrap_or_else(|| "https://libraries.minecraft.net/".into());
    let base = if base.ends_with('/') { base } else { format!("{base}/") };
    Some(format!("{base}{}", path.to_string_lossy().replace('\\', "/")))
}

pub fn artifact_sha1(library: &Library) -> Option<String> {
    library
        .downloads
        .as_ref()
        .and_then(|d| d.artifact.as_ref())
        .and_then(|a| a.sha1.clone())
}

pub fn artifact_size(library: &Library) -> Option<u64> {
    library
        .downloads
        .as_ref()
        .and_then(|d| d.artifact.as_ref())
        .and_then(|a| a.size)
}

pub fn native_classifier(library: &Library) -> Option<String> {
    let natives = library.natives.as_ref()?;
    natives
        .get(os_name())
        .or_else(|| natives.get("windows").filter(|_| cfg!(windows)))
        .cloned()
        .map(|value| value.replace("${arch}", if cfg!(target_pointer_width = "64") { "64" } else { "32" }))
}

pub async fn fetch_manifest(http: &reqwest::Client, paths: &Paths) -> Result<VersionManifest> {
    let cache_file = paths.downloads_cache().join("version_manifest_v2.json");
    if let Ok(metadata) = std::fs::metadata(&cache_file) {
        if let Ok(modified) = metadata.modified() {
            if modified.elapsed().unwrap_or(Duration::from_secs(3600)) < Duration::from_secs(600) {
                if let Ok(raw) = std::fs::read_to_string(&cache_file) {
                    if let Ok(manifest) = serde_json::from_str::<VersionManifest>(&raw) {
                        return Ok(manifest);
                    }
                }
            }
        }
    }
    let response = http
        .get(VERSION_MANIFEST_URL)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось загрузить список версий Minecraft", e))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "http_status",
            format!("Список версий недоступен (HTTP {})", response.status()),
        ));
    }
    let manifest: VersionManifest = response.json().await?;
    if let Some(parent) = cache_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string(&manifest) {
        let _ = std::fs::write(&cache_file, raw);
    }
    Ok(manifest)
}

pub async fn fetch_version_json(
    http: &reqwest::Client,
    paths: &Paths,
    version_id: &str,
    manifest: Option<&VersionManifest>,
) -> Result<VersionJson> {
    let file = paths.versions().join(version_id).join(format!("{version_id}.json"));
    if file.exists() {
        let raw = std::fs::read_to_string(&file)?;
        if let Ok(json) = serde_json::from_str::<VersionJson>(&raw) {
            return Ok(json);
        }
    }
    let summary = match manifest {
        Some(manifest) => manifest.versions.iter().find(|v| v.id == version_id).cloned(),
        None => {
            let manifest = fetch_manifest(http, paths).await?;
            manifest.versions.iter().find(|v| v.id == version_id).cloned()
        }
    };
    let summary = summary.ok_or_else(|| {
        AppError::not_found(format!("Версия {version_id} не найдена в манифесте Mojang"))
    })?;
    let response = http.get(&summary.url).send().await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "http_status",
            format!("Не удалось получить version JSON ({})", response.status()),
        ));
    }
    let bytes = response.bytes().await?;
    if let Some(expected) = &summary.sha1 {
        let actual = crate::download::sha1_bytes(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(AppError::new(
                "sha1_mismatch",
                "version JSON повреждён при загрузке",
            ));
        }
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&file, &bytes)?;
    let json: VersionJson = serde_json::from_slice(&bytes)?;
    Ok(json)
}

pub async fn resolve_version(
    http: &reqwest::Client,
    paths: &Paths,
    version_id: &str,
    manifest: Option<&VersionManifest>,
) -> Result<ResolvedVersion> {
    let mut chain: Vec<VersionJson> = Vec::new();
    let mut current = version_id.to_string();
    for _ in 0..6 {
        let json = fetch_version_json(http, paths, &current, manifest).await?;
        let parent = json.inherits_from.clone();
        chain.push(json);
        match parent {
            Some(parent) if !parent.is_empty() => current = parent,
            _ => break,
        }
    }

    let base = chain
        .last()
        .ok_or_else(|| AppError::not_found("Пустой список версий"))?;

    let mut libraries: Vec<Library> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for json in chain.iter().rev() {
        for library in &json.libraries {
            if seen.insert(library.name.clone()) {
                libraries.push(library.clone());
            } else if let Some(existing) = libraries.iter_mut().find(|l| l.name == library.name) {
                *existing = library.clone();
            }
        }
    }

    let main_class = chain
        .iter()
        .find_map(|json| json.main_class.clone())
        .ok_or_else(|| AppError::new("version", "В version JSON отсутствует mainClass"))?;

    let mut game_args: Vec<ArgumentValue> = Vec::new();
    let mut jvm_args: Vec<ArgumentValue> = Vec::new();
    let mut minecraft_arguments: Option<String> = None;
    for json in chain.iter().rev() {
        if let Some(arguments) = &json.arguments {
            game_args.extend(arguments.game.clone());
            jvm_args.extend(arguments.jvm.clone());
        }
        if json.minecraft_arguments.is_some() {
            minecraft_arguments = json.minecraft_arguments.clone();
        }
    }

    let asset_index = chain
        .iter()
        .find_map(|json| json.asset_index.clone())
        .or_else(|| base.asset_index.clone());
    let assets = chain
        .iter()
        .find_map(|json| json.assets.clone())
        .unwrap_or_else(|| "legacy".into());
    let downloads = chain
        .iter()
        .find_map(|json| json.downloads.clone())
        .or_else(|| base.downloads.clone());
    let java_version = chain
        .iter()
        .find_map(|json| json.java_version.clone())
        .or_else(|| base.java_version.clone());
    let logging = chain.iter().find_map(|json| json.logging.clone());
    let release_time = chain
        .iter()
        .find_map(|json| json.release_time.clone())
        .or_else(|| base.release_time.clone());

    Ok(ResolvedVersion {
        id: version_id.to_string(),
        base_id: base.id.clone(),
        main_class,
        libraries,
        arguments: Arguments {
            game: game_args,
            jvm: jvm_args,
        },
        minecraft_arguments,
        asset_index,
        assets,
        downloads,
        java_version,
        logging,
        release_time,
    })
}

pub fn write_version_json(paths: &Paths, json: &VersionJson) -> Result<PathBuf> {
    let dir = paths.versions().join(&json.id);
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.json", json.id));
    std::fs::write(&file, serde_json::to_string_pretty(json)?)?;
    Ok(file)
}

pub fn copy_version_json(paths: &Paths, source: &Path, id: &str) -> Result<()> {
    let dir = paths.versions().join(id);
    std::fs::create_dir_all(&dir)?;
    std::fs::copy(source, dir.join(format!("{id}.json")))
        .map_err(|e| AppError::io("Не удалось скопировать version JSON", e))?;
    Ok(())
}

pub fn java_major_for_game(game_version: &str) -> u32 {
    let release = game_version.split('-').next().unwrap_or(game_version);
    let mut parts = release.split('.');
    let major: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(1);
    let minor: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let patch: u32 = parts
        .next()
        .and_then(|p| p.split('.').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);

    if major >= 2 {
        return 21;
    }
    if minor == 0 {
        return 8;
    }
    if minor <= 16 {
        return 8;
    }
    if minor == 17 {
        return 16;
    }
    if minor <= 20 && !(minor == 20 && patch >= 5) {
        return 17;
    }
    21
}
