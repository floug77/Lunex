
use crate::content::{safe_target, InstallOutcome, ManualFile};
use crate::download::{download_many, DownloadFile};
use crate::error::{AppError, Result};
use crate::instances::{ensure_layout, save_instance, Instance, InstanceSettings, LoaderInfo};
use crate::loaders::install_loader;
use crate::state::db::InstalledContent;
use crate::state::paths::Paths;
use crate::state::settings::Settings;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MrpackIndex {
    #[serde(default)]
    #[allow(dead_code)]
    format_version: u32,
    #[serde(default)]
    game: String,
    #[serde(default)]
    version_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    #[allow(dead_code)]
    summary: Option<String>,
    #[serde(default)]
    files: Vec<MrpackFile>,
    #[serde(default)]
    dependencies: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
struct MrpackFile {
    path: String,
    #[serde(default)]
    hashes: HashMap<String, String>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default, rename = "fileSize")]
    file_size: u64,
    #[serde(default)]
    env: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Deserialize)]
struct CfManifest {
    minecraft: CfMinecraft,
    #[serde(default)]
    files: Vec<CfFile>,
    #[serde(default)]
    overrides: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct CfMinecraft {
    version: String,
    #[serde(default, rename = "modLoaders")]
    mod_loaders: Vec<CfLoader>,
}

#[derive(Debug, Clone, Deserialize)]
struct CfLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct CfFile {
    #[serde(rename = "projectID")]
    project_id: u64,
    #[serde(rename = "fileID")]
    file_id: u64,
    #[serde(default)]
    required: bool,
}

fn parse_loader(dependencies: &HashMap<String, String>) -> LoaderInfo {
    if let Some(version) = dependencies.get("fabric-loader") {
        return LoaderInfo {
            kind: "fabric".into(),
            version: version.clone(),
        };
    }
    if let Some(version) = dependencies.get("quilt-loader") {
        return LoaderInfo {
            kind: "quilt".into(),
            version: version.clone(),
        };
    }
    if let Some(version) = dependencies.get("neoforge") {
        return LoaderInfo {
            kind: "neoforge".into(),
            version: version.clone(),
        };
    }
    if let Some(version) = dependencies.get("forge") {
        return LoaderInfo {
            kind: "forge".into(),
            version: version.clone(),
        };
    }
    LoaderInfo::vanilla()
}

fn loader_dependency(loader: &LoaderInfo) -> Option<(&'static str, String)> {
    if loader.is_vanilla() {
        return None;
    }
    let key = match loader.kind.as_str() {
        "fabric" => "fabric-loader",
        "quilt" => "quilt-loader",
        "neoforge" => "neoforge",
        "forge" => "forge",
        _ => return None,
    };
    Some((key, loader.version.clone()))
}

fn read_zip_json<T: for<'de> Deserialize<'de>>(path: &Path, name: &str) -> Result<T> {
    let file = std::fs::File::open(path)?;
    let mut zip = zip::ZipArchive::new(file)?;
    let mut entry = zip
        .by_name(name)
        .map_err(|_| AppError::new("modpack", format!("В архиве нет файла {name}")))?;
    let mut raw = String::new();
    entry.read_to_string(&mut raw)?;
    serde_json::from_str(&raw)
        .map_err(|e| AppError::new("modpack", format!("Некорректный {name}: {e}")))
}

fn create_instance_record(
    paths: &Paths,
    settings: &Settings,
    name: &str,
    game_version: &str,
    loader: LoaderInfo,
) -> Instance {
    let now = chrono::Utc::now().timestamp();
    let instance = Instance {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.trim().to_string(),
        icon: None,
        game_version: game_version.to_string(),
        version_id: game_version.to_string(),
        loader,
        group: None,
        created_at: now,
        last_played: None,
        play_time_secs: 0,
        settings: InstanceSettings::from_global(settings),
    };
    let _ = ensure_layout(paths, &instance.id);
    instance
}

fn content_kind_for_path(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    if lower.starts_with("resourcepacks/") {
        "resourcepack"
    } else if lower.starts_with("shaderpacks/") {
        "shader"
    } else if lower.starts_with("datapacks/") {
        "datapack"
    } else {
        "mod"
    }
}

pub async fn install_mrpack(
    app: &AppHandle,
    state: &AppState,
    paths: &Paths,
    mrpack: &Path,
    name_override: Option<&str>,
) -> Result<Instance> {
    let index: MrpackIndex = read_zip_json(mrpack, "modrinth.index.json")?;
    if index.game != "minecraft" && !index.game.is_empty() {
        return Err(AppError::new(
            "modpack",
            "Этот .mrpack не для Minecraft",
        ));
    }
    let game_version = index
        .dependencies
        .get("minecraft")
        .cloned()
        .ok_or_else(|| AppError::new("modpack", "В .mrpack не указана версия Minecraft"))?;
    let loader = parse_loader(&index.dependencies);
    let name = name_override
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(&index.name);
    let name = if name.trim().is_empty() {
        "Импортированный модпак"
    } else {
        name
    };

    let settings = state.settings();
    let mut instance = create_instance_record(paths, &settings, name, &game_version, loader);
    let game_dir = instance.game_dir(paths);

    let version_id = install_loader(
        app,
        state,
        paths,
        &settings,
        &instance.loader.kind,
        &instance.game_version,
        &instance.loader.version,
        &game_dir,
    )
    .await?;
    instance.version_id = version_id;

    let mut files = Vec::new();
    for file in &index.files {
        if file
            .env
            .as_ref()
            .and_then(|env| env.get("client"))
            .map(|value| value == "unsupported")
            .unwrap_or(false)
        {
            continue;
        }
        let Some(url) = file.downloads.first() else {
            continue;
        };
        let dest = safe_target(&game_dir, &file.path)?;
        let mut download = DownloadFile::new(url.clone(), dest);
        download.sha1 = file.hashes.get("sha1").cloned();
        download.size = if file.file_size > 0 {
            Some(file.file_size)
        } else {
            None
        };
        download.label = Some(file.path.clone());
        files.push(download);
    }
    if !files.is_empty() {
        download_many(
            app,
            &state.client(),
            &state.downloads,
            files,
            settings.download_threads as usize,
            settings.speed_limit_kbps,
            "Файлы модпака",
        )
        .await?;
    }

    extract_overrides(mrpack, &game_dir, &["overrides", "client-overrides"])?;
    save_instance(paths, &instance)?;

    record_mrpack_content(state, &instance, &game_dir, &index).await;
    Ok(instance)
}

async fn record_mrpack_content(
    state: &AppState,
    instance: &Instance,
    game_dir: &Path,
    index: &MrpackIndex,
) {
    let mut hashes = Vec::new();
    for file in &index.files {
        if let Some(hash) = file.hashes.get("sha1") {
            hashes.push(hash.clone());
        }
    }
    if hashes.is_empty() {
        return;
    }
    let settings = state.settings();
    let Ok(response) = crate::content::modrinth::versions_by_hashes(
        &state.client(),
        &settings.modrinth_user_agent,
        &hashes,
    )
    .await
    else {
        return;
    };
    let db = state.db.lock();
    for file in &index.files {
        let Some(hash) = file.hashes.get("sha1") else {
            continue;
        };
        let Some(version) = response.get(hash) else {
            continue;
        };
        let file_name = Path::new(&file.path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let _ = crate::state::db::record_content(
            &db,
            &InstalledContent {
                instance_id: instance.id.clone(),
                source: "modrinth".into(),
                project_id: version["project_id"].as_str().unwrap_or_default().to_string(),
                version_id: version["id"].as_str().unwrap_or_default().to_string(),
                kind: content_kind_for_path(&file.path).to_string(),
                file_name,
                sha1: Some(hash.clone()),
                download_url: file.downloads.first().cloned(),
                title: version["name"].as_str().unwrap_or_default().to_string(),
                installed_at: chrono::Utc::now().timestamp(),
            },
        );
    }
    let _ = game_dir;
}

fn extract_overrides(archive: &Path, target: &Path, prefixes: &[&str]) -> Result<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let name_str = name.to_string_lossy().replace('\\', "/");
        let Some((prefix, relative)) = prefixes.iter().find_map(|prefix| {
            name_str
                .strip_prefix(&format!("{prefix}/"))
                .map(|relative| (*prefix, relative))
        }) else {
            continue;
        };
        if relative.is_empty() || entry.is_dir() {
            continue;
        }
        let dest = safe_target(target, relative)?;
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&dest)?;
        std::io::copy(&mut entry, &mut out)?;
        let _ = prefix;
    }
    Ok(())
}

pub async fn install_curseforge_zip(
    app: &AppHandle,
    state: &AppState,
    paths: &Paths,
    archive: &Path,
    name_override: Option<&str>,
) -> Result<(Instance, Vec<ManualFile>)> {
    let manifest: CfManifest = read_zip_json(archive, "manifest.json")?;
    let loader_id = manifest
        .minecraft
        .mod_loaders
        .iter()
        .find(|loader| loader.primary)
        .or_else(|| manifest.minecraft.mod_loaders.first())
        .map(|loader| loader.id.clone())
        .unwrap_or_default();
    let (kind, version) = loader_id
        .split_once('-')
        .map(|(kind, version)| (kind.to_string(), version.to_string()))
        .unwrap_or_else(|| ("vanilla".into(), String::new()));
    let loader = if kind == "vanilla" || kind.is_empty() {
        LoaderInfo::vanilla()
    } else {
        LoaderInfo {
            kind,
            version,
        }
    };

    let name = name_override
        .filter(|name| !name.trim().is_empty())
        .or(manifest.name.as_deref())
        .unwrap_or("CurseForge модпак");
    let settings = state.settings();
    let mut instance = create_instance_record(paths, &settings, name, &manifest.minecraft.version, loader);
    let game_dir = instance.game_dir(paths);
    let version_id = install_loader(
        app,
        state,
        paths,
        &settings,
        &instance.loader.kind,
        &instance.game_version,
        &instance.loader.version,
        &game_dir,
    )
    .await?;
    instance.version_id = version_id;

    let provider = crate::content::provider(&state.client(), &settings, "curseforge")?;
    let mut downloads = Vec::new();
    let mut manual = Vec::new();
    for file in &manifest.files {
        let project_id = file.project_id.to_string();
        let file_id = file.file_id.to_string();
        let version = match provider.version(&project_id, &file_id).await {
            Ok(version) => version,
            Err(error) => {
                if file.required {
                    return Err(error);
                }
                continue;
            }
        };
        let Some(content_file) = version.primary_file().cloned() else {
            continue;
        };
        match content_file.url {
            Some(url) => {
                let dest = game_dir.join("mods").join(&content_file.filename);
                let mut download = DownloadFile::new(url.clone(), dest);
                download.sha1 = content_file.sha1.clone();
                download.size = Some(content_file.size);
                download.label = Some(content_file.filename.clone());
                downloads.push(download);
            }
            None => {
                let url = provider
                    .project(&project_id)
                    .await
                    .map(|detail| provider.project_url(&detail.project))
                    .unwrap_or_else(|_| {
                        format!("https://www.curseforge.com/projects/{project_id}")
                    });
                manual.push(ManualFile {
                    project_id: project_id.clone(),
                    title: version.name.clone(),
                    file_name: content_file.filename.clone(),
                    url,
                    reason: "Автор запретил сторонние загрузки. Скачайте файл вручную.".into(),
                });
            }
        }
    }
    if !downloads.is_empty() {
        download_many(
            app,
            &state.client(),
            &state.downloads,
            downloads,
            settings.download_threads as usize,
            settings.speed_limit_kbps,
            "Файлы модпака",
        )
        .await?;
    }

    let overrides = if manifest.overrides.trim().is_empty() {
        "overrides"
    } else {
        manifest.overrides.as_str()
    };
    extract_overrides(archive, &game_dir, &[overrides])?;
    save_instance(paths, &instance)?;
    Ok((instance, manual))
}

pub fn export_mrpack(
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    destination: &Path,
) -> Result<()> {
    let game_dir = instance.game_dir(paths);
    let content = {
        let connection = state.db.lock();
        crate::state::db::list_content(&connection, &instance.id)?
    };

    let mut files = Vec::new();
    for item in &content {
        let relative = if item.kind == "mod" {
            format!("mods/{}", item.file_name)
        } else if item.kind == "resourcepack" {
            format!("resourcepacks/{}", item.file_name)
        } else if item.kind == "shader" {
            format!("shaderpacks/{}", item.file_name)
        } else if item.kind == "datapack" {
            format!("datapacks/{}", item.file_name)
        } else {
            continue;
        };
        let path = game_dir.join(&relative);
        if !path.is_file() {
            continue;
        }
        let Some(url) = &item.download_url else {
            continue;
        };
        let sha1 = crate::download::sha1_file(&path).ok();
        let sha512 = sha512_file(&path).ok();
        let mut hashes = BTreeMap::new();
        if let Some(sha1) = sha1 {
            hashes.insert("sha1".to_string(), sha1);
        }
        if let Some(sha512) = sha512 {
            hashes.insert("sha512".to_string(), sha512);
        }
        files.push(serde_json::json!({
            "path": relative,
            "hashes": hashes,
            "env": { "client": "required", "server": "optional" },
            "downloads": [url],
            "fileSize": std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
        }));
    }

    let mut dependencies = serde_json::Map::new();
    dependencies.insert(
        "minecraft".into(),
        serde_json::Value::String(instance.game_version.clone()),
    );
    if let Some((key, version)) = loader_dependency(&instance.loader) {
        dependencies.insert(key.into(), serde_json::Value::String(version));
    }

    let index = serde_json::json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": "1.0.0",
        "name": instance.name,
        "summary": "",
        "files": files,
        "dependencies": dependencies
    });

    let file = std::fs::File::create(destination)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("modrinth.index.json", options)?;
    zip.write_all(serde_json::to_string_pretty(&index)?.as_bytes())?;

    for entry in ["config", "defaultconfigs"] {
        let dir = game_dir.join(entry);
        if dir.is_dir() {
            add_dir_to_zip(&mut zip, &dir, &format!("overrides/{entry}"), options)?;
        }
    }
    for name in ["options.txt", "servers.dat"] {
        let path = game_dir.join(name);
        if path.is_file() {
            zip.start_file(format!("overrides/{name}"), options)?;
            zip.write_all(&std::fs::read(&path)?)?;
        }
    }
    zip.finish()?;
    Ok(())
}

pub fn export_curseforge(
    state: &AppState,
    instance: &Instance,
    paths: &Paths,
    destination: &Path,
) -> Result<()> {
    let game_dir = instance.game_dir(paths);
    let content = {
        let connection = state.db.lock();
        crate::state::db::list_content(&connection, &instance.id)?
    };
    let mut files = Vec::new();
    for item in &content {
        if item.source != "curseforge" || item.kind != "mod" {
            continue;
        }
        let Ok(project_id) = item.project_id.parse::<u64>() else {
            continue;
        };
        let Ok(file_id) = item.version_id.parse::<u64>() else {
            continue;
        };
        files.push(serde_json::json!({
            "projectID": project_id,
            "fileID": file_id,
            "required": true
        }));
    }

    let loader = if instance.loader.is_vanilla() {
        String::new()
    } else {
        format!("{}-{}", instance.loader.kind, instance.loader.version)
    };
    let manifest = serde_json::json!({
        "minecraft": {
            "version": instance.game_version,
            "modLoaders": if loader.is_empty() { serde_json::json!([]) } else { serde_json::json!([{ "id": loader, "primary": true }]) }
        },
        "manifestType": "minecraftModpack",
        "manifestVersion": 1,
        "name": instance.name,
        "version": "1.0.0",
        "author": "Lunex",
        "files": files,
        "overrides": "overrides"
    });

    let file = std::fs::File::create(destination)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("manifest.json", options)?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    for entry in ["config", "defaultconfigs"] {
        let dir = game_dir.join(entry);
        if dir.is_dir() {
            add_dir_to_zip(&mut zip, &dir, &format!("overrides/{entry}"), options)?;
        }
    }
    for name in ["options.txt", "servers.dat"] {
        let path = game_dir.join(name);
        if path.is_file() {
            zip.start_file(format!("overrides/{name}"), options)?;
            zip.write_all(&std::fs::read(&path)?)?;
        }
    }
    zip.finish()?;
    Ok(())
}

fn add_dir_to_zip(
    zip: &mut zip::ZipWriter<std::fs::File>,
    source: &Path,
    prefix: &str,
    options: zip::write::SimpleFileOptions,
) -> Result<()> {
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let zip_name = format!("{prefix}/{name}");
        if path.is_dir() {
            zip.add_directory(format!("{zip_name}/"), options)?;
            add_dir_to_zip(zip, &path, &zip_name, options)?;
        } else {
            zip.start_file(zip_name, options)?;
            let mut file = std::fs::File::open(&path)?;
            std::io::copy(&mut file, zip)?;
        }
    }
    Ok(())
}

fn sha512_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha512};
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha512::new();
    let mut buffer = vec![0u8; 128 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub async fn download_modpack_archive(
    http: &reqwest::Client,
    paths: &Paths,
    url: &str,
    filename: &str,
) -> Result<PathBuf> {
    let dest = paths.temp().join(filename);
    let cancel = tokio_util::sync::CancellationToken::new();
    crate::download::download_simple(http, url, &dest, None, &cancel).await?;
    Ok(dest)
}

pub fn parse_cf_loader(id: &str) -> LoaderInfo {
    match id.split_once('-') {
        Some((kind, version)) if !kind.is_empty() && !version.is_empty() => LoaderInfo {
            kind: kind.to_string(),
            version: version.to_string(),
        },
        _ => LoaderInfo::vanilla(),
    }
}

pub fn empty_outcome() -> InstallOutcome {
    InstallOutcome {
        installed: Vec::new(),
        manual: Vec::new(),
        skipped: Vec::new(),
    }
}

pub fn verify_sha512(path: &Path, expected: &str) -> Result<()> {
    let actual = sha512_file(path)?;
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(AppError::new(
            "sha512_mismatch",
            format!("Файл {} повреждён", path.display()),
        ));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModpackInfo {
    pub name: String,
    pub version: String,
    pub game_version: String,
    pub loader: LoaderInfo,
    pub file_count: usize,
}

pub fn inspect_mrpack(path: &Path) -> Result<ModpackInfo> {
    let index: MrpackIndex = read_zip_json(path, "modrinth.index.json")?;
    Ok(ModpackInfo {
        name: index.name,
        version: index.version_id,
        game_version: index
            .dependencies
            .get("minecraft")
            .cloned()
            .unwrap_or_default(),
        loader: parse_loader(&index.dependencies),
        file_count: index.files.len(),
    })
}

pub fn inspect_curseforge(path: &Path) -> Result<ModpackInfo> {
    let manifest: CfManifest = read_zip_json(path, "manifest.json")?;
    let loader_id = manifest
        .minecraft
        .mod_loaders
        .iter()
        .find(|loader| loader.primary)
        .or_else(|| manifest.minecraft.mod_loaders.first())
        .map(|loader| loader.id.clone())
        .unwrap_or_default();
    Ok(ModpackInfo {
        name: manifest.name.unwrap_or_else(|| "CurseForge модпак".into()),
        version: manifest.version.unwrap_or_default(),
        game_version: manifest.minecraft.version,
        loader: parse_cf_loader(&loader_id),
        file_count: manifest.files.len(),
    })
}

