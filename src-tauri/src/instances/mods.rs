
use crate::download::sha1_file;
use crate::error::{AppError, Result};
use crate::instances::{mods_dir, Instance};
use crate::state::paths::Paths;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModEntry {
    pub file_name: String,
    pub title: String,
    pub version: String,
    pub mod_id: Option<String>,
    pub enabled: bool,
    pub size: u64,
    pub sha1: Option<String>,
    pub icon: Option<String>,
    pub source: Option<String>,
    pub project_id: Option<String>,
    pub installed_version_id: Option<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub minecraft_requirement: Option<String>,
    #[serde(default)]
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct JarMetadata {
    pub title: Option<String>,
    pub version: Option<String>,
    pub mod_id: Option<String>,
    pub icon_bytes: Option<Vec<u8>>,
    pub loaders: Vec<String>,
    pub minecraft_requirement: Option<String>,
    pub dependencies: Vec<String>,
}

pub fn list_mods(instance: &Instance, paths: &Paths) -> Result<Vec<ModEntry>> {
    let dir = mods_dir(instance, paths);
    std::fs::create_dir_all(&dir)?;
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(result);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        let is_jar = file_name.ends_with(".jar") || file_name.ends_with(".jar.disabled");
        if !is_jar {
            continue;
        }
        let enabled = !file_name.ends_with(".disabled");
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        let metadata = read_jar_metadata(&path).unwrap_or_default();
        let sha1 = sha1_file(&path).ok();

        let icon = if let Some(bytes) = metadata.icon_bytes {
            let icon_dir = paths.instance_dir(&instance.id).join(".lunex").join("icons");
            let _ = std::fs::create_dir_all(&icon_dir);
            let name = format!("{}.png", sha1.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string()));
            let icon_path = icon_dir.join(name);
            if !icon_path.is_file() {
                let _ = std::fs::write(&icon_path, bytes);
            }
            Some(icon_path.to_string_lossy().to_string())
        } else {
            None
        };

        result.push(ModEntry {
            title: metadata
                .title
                .clone()
                .unwrap_or_else(|| strip_mod_name(&file_name)),
            version: metadata.version.unwrap_or_else(|| "—".into()),
            mod_id: metadata.mod_id,
            enabled,
            size,
            sha1,
            icon,
            source: None,
            project_id: None,
            installed_version_id: None,
            loaders: metadata.loaders,
            minecraft_requirement: metadata.minecraft_requirement,
            dependencies: metadata.dependencies,
            file_name,
        });
    }
    result.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(result)
}

fn strip_mod_name(file_name: &str) -> String {
    file_name
        .trim_end_matches(".disabled")
        .trim_end_matches(".jar")
        .to_string()
}

pub fn read_jar_metadata(path: &Path) -> Result<JarMetadata> {
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut metadata = JarMetadata::default();

    for candidate in ["fabric.mod.json", "quilt.mod.json"] {
        let raw = match archive.by_name(candidate) {
            Ok(mut entry) => {
                let mut raw = String::new();
                entry.read_to_string(&mut raw)?;
                raw
            }
            Err(_) => continue,
        };
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) {
            if candidate == "fabric.mod.json" {
                metadata.title = json["name"].as_str().map(|s| s.to_string());
                metadata.version = json["version"].as_str().map(|s| s.to_string());
                metadata.mod_id = json["id"].as_str().map(|s| s.to_string());
                metadata.loaders.push("fabric".into());
                metadata.minecraft_requirement = json
                    .get("depends")
                    .and_then(|depends| depends.get("minecraft"))
                    .and_then(json_version_span);
                metadata.dependencies = metadata_dependencies(&json["depends"]);
                if let Some(icon) = json["icon"].as_str() {
                    metadata.icon_bytes = read_zip_entry(&mut archive, icon);
                }
            } else {
                let loader = &json["quilt_loader"];
                metadata.mod_id = loader["id"].as_str().map(|s| s.to_string());
                metadata.version = loader["version"].as_str().map(|s| s.to_string());
                metadata.title = loader["metadata"]["name"]
                    .as_str()
                    .map(|s| s.to_string());
                metadata.loaders.push("quilt".into());
                metadata.minecraft_requirement =
                    quilt_minecraft_requirement(&loader["depends"]);
                metadata.dependencies = quilt_dependencies(&loader["depends"]);
                if let Some(icon) = loader["metadata"]["icon"].as_str() {
                    metadata.icon_bytes = read_zip_entry(&mut archive, icon);
                }
            }
            if metadata.title.is_some() {
                return Ok(metadata);
            }
        }
    }

    for candidate in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        let raw = match archive.by_name(candidate) {
            Ok(mut entry) => {
                let mut raw = String::new();
                entry.read_to_string(&mut raw)?;
                raw
            }
            Err(_) => continue,
        };
        let raw = raw.replace("${file.jarVersion}", "1.0.0");
        if let Ok(value) = raw.parse::<toml::Value>() {
            metadata.loaders.push(if candidate.contains("neoforge") {
                "neoforge".into()
            } else {
                "forge".into()
            });
            metadata.minecraft_requirement = forge_minecraft_requirement(&value);
            metadata.dependencies = forge_dependencies(&value);
            if let Some(mods) = value.get("mods").and_then(|m| m.as_array()) {
                if let Some(first) = mods.first() {
                    metadata.mod_id = first
                        .get("modId")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    metadata.title = first
                        .get("displayName")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    metadata.version = first
                        .get("version")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    if let Some(logo) = first.get("logoFile").and_then(|v| v.as_str()) {
                        metadata.icon_bytes = read_zip_entry(&mut archive, logo);
                    }
                }
            }
        }
        if metadata.title.is_some() {
            return Ok(metadata);
        }
    }

    if let Ok(mut entry) = archive.by_name("META-INF/MANIFEST.MF") {
        let mut raw = String::new();
        entry.read_to_string(&mut raw)?;
        for line in raw.lines() {
            if let Some(value) = line.strip_prefix("Implementation-Title: ") {
                metadata.title = Some(value.trim().to_string());
            }
            if let Some(value) = line.strip_prefix("Implementation-Version: ") {
                metadata.version = Some(value.trim().to_string());
            }
        }
    }
    Ok(metadata)
}

fn json_version_span(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
        serde_json::Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .filter_map(|item| item.as_str().map(|text| text.to_string()))
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(", "))
            }
        }
        _ => None,
    }
}

fn quilt_minecraft_requirement(depends: &serde_json::Value) -> Option<String> {
    match depends {
        serde_json::Value::Array(items) => items
            .iter()
            .find(|item| item.get("id").and_then(|id| id.as_str()) == Some("minecraft"))
            .and_then(|item| json_version_span(&item["versions"])),
        serde_json::Value::Object(map) => map.get("minecraft").and_then(json_version_span),
        _ => None,
    }
}

fn system_dependency(id: &str) -> bool {
    matches!(
        id,
        "minecraft" | "java" | "fabricloader" | "fabric-loader" | "forge" | "neoforge" | "quilt_loader"
    )
}

fn metadata_dependencies(depends: &serde_json::Value) -> Vec<String> {
    let Some(map) = depends.as_object() else {
        return Vec::new();
    };
    map.keys()
        .filter(|id| !system_dependency(id))
        .cloned()
        .collect()
}

fn quilt_dependencies(depends: &serde_json::Value) -> Vec<String> {
    let mut result = Vec::new();
    match depends {
        serde_json::Value::Array(items) => {
            for item in items {
                if let Some(id) = item.get("id").and_then(|id| id.as_str()) {
                    if !system_dependency(id) {
                        result.push(id.to_string());
                    }
                }
            }
        }
        serde_json::Value::Object(map) => {
            for id in map.keys() {
                if !system_dependency(id) {
                    result.push(id.clone());
                }
            }
        }
        _ => {}
    }
    result
}

fn forge_dependencies(value: &toml::Value) -> Vec<String> {
    let mut result = Vec::new();
    let Some(dependencies) = value.get("dependencies").and_then(|deps| deps.as_table()) else {
        return result;
    };
    for list in dependencies.values() {
        let Some(list) = list.as_array() else {
            continue;
        };
        for dependency in list {
            if let Some(id) = dependency.get("modId").and_then(|id| id.as_str()) {
                if !system_dependency(id) && !result.iter().any(|item| item == id) {
                    result.push(id.to_string());
                }
            }
        }
    }
    result
}

fn forge_minecraft_requirement(value: &toml::Value) -> Option<String> {
    let dependencies = value.get("dependencies")?.as_table()?;
    for list in dependencies.values() {
        let Some(list) = list.as_array() else {
            continue;
        };
        for dependency in list {
            if dependency.get("modId").and_then(|id| id.as_str()) == Some("minecraft") {
                return dependency
                    .get("versionRange")
                    .and_then(|range| range.as_str())
                    .map(|range| range.to_string());
            }
        }
    }
    None
}

fn read_zip_entry(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let clean = name.trim_start_matches('/');
    let mut entry = archive.by_name(clean).ok()?;
    if entry.size() > 4 * 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).ok()?;
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8]) {
        Some(bytes)
    } else {
        None
    }
}

pub fn toggle_mod(instance: &Instance, paths: &Paths, file_name: &str, enabled: bool) -> Result<String> {
    let dir = mods_dir(instance, paths);
    let source = dir.join(file_name);
    if !source.is_file() {
        return Err(AppError::not_found(format!("Мод {file_name} не найден")));
    }
    let target_name = if enabled {
        file_name.trim_end_matches(".disabled").to_string()
    } else if file_name.ends_with(".disabled") {
        file_name.to_string()
    } else {
        format!("{file_name}.disabled")
    };
    let target = dir.join(&target_name);
    if target.exists() {
        return Err(AppError::new(
            "mod_exists",
            format!("Файл {target_name} уже существует"),
        ));
    }
    std::fs::rename(&source, &target)
        .map_err(|e| AppError::io("Не удалось переименовать мод", e))?;
    Ok(target_name)
}

pub fn delete_mod(instance: &Instance, paths: &Paths, file_name: &str) -> Result<()> {
    let path = mods_dir(instance, paths).join(file_name);
    if !path.is_file() {
        return Err(AppError::not_found("Мод не найден"));
    }
    std::fs::remove_file(&path)
        .map_err(|e| AppError::io("Не удалось удалить мод", e))?;
    Ok(())
}

pub fn add_mod_files(instance: &Instance, paths: &Paths, files: &[String]) -> Result<Vec<String>> {
    let dir = mods_dir(instance, paths);
    std::fs::create_dir_all(&dir)?;
    let mut added = Vec::new();
    for file in files {
        let source = PathBuf::from(file);
        if !source.is_file() {
            continue;
        }
        let is_jar = source
            .extension()
            .map(|ext| ext.eq_ignore_ascii_case("jar"))
            .unwrap_or(false);
        if !is_jar {
            return Err(AppError::new(
                "mod_format",
                format!("{} — не jar-файл", source.display()),
            ));
        }
        let name = source
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("mod-{}.jar", uuid::Uuid::new_v4()));
        let mut target = dir.join(&name);
        let mut counter = 1;
        while target.exists() {
            target = dir.join(format!(
                "{}-{counter}.jar",
                name.trim_end_matches(".jar")
            ));
            counter += 1;
        }
        std::fs::copy(&source, &target)
            .map_err(|e| AppError::io(format!("Не удалось скопировать {}", source.display()), e))?;
        added.push(
            target
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
        );
    }
    Ok(added)
}

pub fn mod_hashes(instance: &Instance, paths: &Paths) -> Result<Vec<(String, String)>> {
    let dir = mods_dir(instance, paths);
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(result);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_file() && name.ends_with(".jar") {
            if let Ok(hash) = sha1_file(&path) {
                result.push((name, hash));
            }
        }
    }
    Ok(result)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackEntry {
    pub file_name: String,
    pub title: String,
    pub size: u64,
    pub is_dir: bool,
    pub enabled: bool,
    pub sha1: Option<String>,
    pub source: Option<String>,
    pub project_id: Option<String>,
}

pub fn list_packs(instance: &Instance, paths: &Paths, kind: &str) -> Result<Vec<PackEntry>> {
    let dir = crate::instances::content_dir(instance, paths, kind);
    std::fs::create_dir_all(&dir)?;
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(result);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let is_dir = path.is_dir();
        if !is_dir
            && !(name.ends_with(".zip") || name.ends_with(".jar") || name.ends_with(".disabled"))
        {
            continue;
        }
        let enabled = !name.ends_with(".disabled");
        let size = if is_dir {
            0
        } else {
            entry.metadata().map(|meta| meta.len()).unwrap_or(0)
        };
        let sha1 = if is_dir { None } else { sha1_file(&path).ok() };
        result.push(PackEntry {
            title: strip_mod_name(&name),
            file_name: name,
            size,
            is_dir,
            enabled,
            sha1,
            source: None,
            project_id: None,
        });
    }
    result.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(result)
}

pub fn toggle_pack(
    instance: &Instance,
    paths: &Paths,
    kind: &str,
    file_name: &str,
    enabled: bool,
) -> Result<String> {
    let dir = crate::instances::content_dir(instance, paths, kind);
    let source = dir.join(file_name);
    if !source.exists() {
        return Err(AppError::not_found("Файл не найден"));
    }
    let target_name = if enabled {
        file_name.trim_end_matches(".disabled").to_string()
    } else if file_name.ends_with(".disabled") {
        file_name.to_string()
    } else {
        format!("{file_name}.disabled")
    };
    let target = dir.join(&target_name);
    if target.exists() {
        return Err(AppError::new("pack_exists", "Файл с таким именем уже существует"));
    }
    std::fs::rename(&source, &target)?;
    Ok(target_name)
}

pub fn delete_pack(instance: &Instance, paths: &Paths, kind: &str, file_name: &str) -> Result<()> {
    let path = crate::instances::content_dir(instance, paths, kind).join(file_name);
    if path.is_dir() {
        std::fs::remove_dir_all(path)?;
    } else if path.is_file() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
