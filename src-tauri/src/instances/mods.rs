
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

pub(crate) fn loader_kind(instance: &Instance) -> String {
    let kind = instance.loader.kind.trim().to_lowercase();
    if kind.is_empty() {
        "vanilla".to_string()
    } else {
        kind
    }
}

pub(crate) fn is_mod_file_name(file_name: &str) -> bool {
    if file_name.is_empty() || file_name.contains(['/', '\\']) {
        return false;
    }
    let mut components = Path::new(file_name).components();
    let single = matches!(components.next(), Some(std::path::Component::Normal(_)))
        && components.next().is_none();
    single && (file_name.ends_with(".jar") || file_name.ends_with(".jar.disabled"))
}

pub(crate) fn counterpart_file_name(file_name: &str) -> Option<String> {
    if let Some(base) = file_name.strip_suffix(".disabled") {
        Some(base.to_string())
    } else if file_name.ends_with(".jar") {
        Some(format!("{file_name}.disabled"))
    } else {
        None
    }
}

fn same_file_content(left: &Path, right: &Path) -> bool {
    match (sha1_file(left), sha1_file(right)) {
        (Ok(a), Ok(b)) => a.eq_ignore_ascii_case(&b),
        _ => false,
    }
}

pub(crate) fn copy_mod_file(source: &Path, target: &Path) -> Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| AppError::msg("Некорректный путь к моду"))?;
    std::fs::create_dir_all(parent)?;
    let temp = parent.join(format!(
        ".{}.tmp-{}",
        target
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "mod".into()),
        uuid::Uuid::new_v4()
    ));
    std::fs::copy(source, &temp)
        .map_err(|e| AppError::io("Не удалось скопировать мод", e))?;
    if target.exists() {
        let _ = std::fs::remove_file(target);
    }
    if let Err(error) = std::fs::rename(&temp, target) {
        let _ = std::fs::remove_file(&temp);
        return Err(AppError::io("Не удалось сохранить мод", error));
    }
    Ok(())
}

pub(crate) fn validate_migration_instances(source: &Instance, target: &Instance) -> Result<()> {
    if source.id == target.id {
        return Err(AppError::new(
            "invalid_target",
            "Выберите другую целевую сборку.",
        ));
    }
    let source_loader = loader_kind(source);
    let target_loader = loader_kind(target);
    if source_loader != target_loader {
        return Err(AppError::new(
            "loader_mismatch",
            format!(
                "Перенос модов возможен только между сборками с одинаковым загрузчиком ({source_loader} → {target_loader})."
            ),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaceOutcome {
    Installed { overwrote: bool },
    Unchanged,
    Conflict,
}

fn matches_content(path: &Path, content_path: &Path, content_sha1: Option<&str>) -> bool {
    if let Some(expected) = content_sha1.filter(|value| !value.is_empty()) {
        return sha1_file(path)
            .map(|actual| actual.eq_ignore_ascii_case(expected))
            .unwrap_or(false);
    }
    same_file_content(content_path, path)
}

/// Places `content_path` (either a source mod jar or a temporary download) at
/// `target_dir/file_name`, preserving the existing `.jar` / `.jar.disabled`
/// conflict rules. When the opposite enabled state already exists in the
/// target with the same content, it is renamed to the desired state.
pub(crate) fn place_mod_file(
    content_path: &Path,
    content_sha1: Option<&str>,
    target_dir: &Path,
    file_name: &str,
    overwrite: bool,
) -> Result<PlaceOutcome> {
    let target_path = target_dir.join(file_name);
    let counterpart = counterpart_file_name(file_name)
        .map(|name| target_dir.join(name))
        .filter(|path| path.is_file());

    if target_path.is_file() {
        if matches_content(&target_path, content_path, content_sha1) {
            return Ok(PlaceOutcome::Unchanged);
        }
        if !overwrite {
            return Ok(PlaceOutcome::Conflict);
        }
        copy_mod_file(content_path, &target_path)?;
        if let Some(path) = counterpart {
            let _ = std::fs::remove_file(path);
        }
        return Ok(PlaceOutcome::Installed { overwrote: true });
    }

    if let Some(path) = counterpart {
        if matches_content(&path, content_path, content_sha1) {
            let _ = std::fs::remove_file(&target_path);
            return match std::fs::rename(&path, &target_path) {
                Ok(()) => Ok(PlaceOutcome::Installed { overwrote: true }),
                Err(_) => {
                    copy_mod_file(content_path, &target_path)?;
                    let _ = std::fs::remove_file(&path);
                    Ok(PlaceOutcome::Installed { overwrote: true })
                }
            };
        }
        if !overwrite {
            return Ok(PlaceOutcome::Conflict);
        }
        copy_mod_file(content_path, &target_path)?;
        let _ = std::fs::remove_file(&path);
        return Ok(PlaceOutcome::Installed { overwrote: true });
    }

    copy_mod_file(content_path, &target_path)?;
    Ok(PlaceOutcome::Installed { overwrote: false })
}

fn version_parts(value: &str) -> Vec<i64> {
    value
        .split(['.', '-', '+'])
        .map(|part| part.parse::<i64>().unwrap_or(0))
        .collect()
}

fn compare_versions(a: &str, b: &str) -> i64 {
    let left = version_parts(a);
    let right = version_parts(b);
    let length = left.len().max(right.len());
    for index in 0..length {
        let x = left.get(index).copied().unwrap_or(0);
        let y = right.get(index).copied().unwrap_or(0);
        if x != y {
            return if x < y { -1 } else { 1 };
        }
    }
    0
}

pub(crate) fn requirement_allows(requirement: &str, version: &str) -> bool {
    let raw = requirement.trim();
    if raw.is_empty() || raw == "*" {
        return true;
    }
    if let Some(captures) = raw
        .trim_matches(['[', ']', '(', ')'])
        .split_once(',')
        .filter(|_| raw.starts_with('[') || raw.starts_with('('))
    {
        let low = compare_versions(version, captures.0.trim());
        let high = compare_versions(version, captures.1.trim());
        let low_ok = if raw.starts_with('[') { low >= 0 } else { low > 0 };
        let high_ok = if raw.ends_with(']') { high <= 0 } else { high < 0 };
        return low_ok && high_ok;
    }
    raw.split("||").map(str::trim).any(|group| {
        if group.contains(['>', '<', '=']) {
            let mut rest = group;
            let mut ok = true;
            while let Some(start) = rest.find(['>', '<', '=']) {
                let tail = &rest[start..];
                let operator_len = if tail.starts_with(">=") || tail.starts_with("<=") || tail.starts_with("==") {
                    2
                } else {
                    1
                };
                let operator = &tail[..operator_len];
                let number = tail[operator_len..]
                    .trim_start()
                    .split(|c: char| !(c.is_ascii_digit() || c == '.'))
                    .next()
                    .unwrap_or_default();
                if number.is_empty() {
                    break;
                }
                let comparison = compare_versions(version, number);
                let passed = match operator {
                    ">=" => comparison >= 0,
                    "<=" => comparison <= 0,
                    ">" => comparison > 0,
                    "<" => comparison < 0,
                    _ => comparison == 0,
                };
                if !passed {
                    ok = false;
                    break;
                }
                rest = &tail[operator_len + number.len()..];
            }
            return ok;
        }
        if group.contains('*') || group.contains('x') {
            let prefix = group.split(['*', 'x']).next().unwrap_or_default().trim_end_matches('.');
            return version == prefix || version.starts_with(&format!("{prefix}."));
        }
        group
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .filter(|token| !token.is_empty())
            .any(|token| token == version)
    })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instances::{InstanceSettings, LoaderInfo};

    fn test_instance(id: &str, game_version: &str, loader: &str) -> Instance {
        Instance {
            id: id.to_string(),
            name: id.to_string(),
            icon: None,
            game_version: game_version.to_string(),
            loader: LoaderInfo {
                kind: loader.to_string(),
                version: "1".into(),
            },
            version_id: format!("{game_version}-{loader}"),
            group: None,
            created_at: 0,
            last_played: None,
            play_time_secs: 0,
            settings: InstanceSettings::default(),
        }
    }

    fn temp_paths() -> Paths {
        let root = std::env::temp_dir().join(format!(
            "lunex-mod-migrate-{}",
            uuid::Uuid::new_v4()
        ));
        Paths::new(root)
    }

    fn write_mod(paths: &Paths, instance_id: &str, name: &str, content: &[u8]) {
        let dir = paths.instance_dir(instance_id).join("minecraft").join("mods");
        std::fs::create_dir_all(&dir).expect("create mods dir");
        std::fs::write(dir.join(name), content).expect("write mod");
    }

    #[test]
    fn rejects_loader_mismatch_and_same_instance() {
        let fabric = test_instance("fabric", "1.21.1", "fabric");
        let forge = test_instance("forge", "1.21.1", "forge");
        let error = validate_migration_instances(&fabric, &forge)
            .expect_err("loader mismatch must fail");
        assert_eq!(error.code, "loader_mismatch");

        let error = validate_migration_instances(&fabric, &fabric)
            .expect_err("same instance must fail");
        assert_eq!(error.code, "invalid_target");
    }

    #[test]
    fn places_mods_and_handles_conflicts() {
        let paths = temp_paths();
        let source = test_instance("source", "1.21.1", "fabric");
        let target = test_instance("target", "1.21.4", "fabric");
        write_mod(&paths, "source", "alpha.jar", b"alpha-v1");
        write_mod(&paths, "source", "beta.jar.disabled", b"beta-v1");
        write_mod(&paths, "source", "gamma.jar", b"gamma-v2");
        write_mod(&paths, "target", "gamma.jar", b"gamma-v1");
        write_mod(&paths, "target", "beta.jar", b"beta-v1");

        let source_dir = mods_dir(&source, &paths);
        let target_dir = mods_dir(&target, &paths);

        let alpha = place_mod_file(
            &source_dir.join("alpha.jar"),
            None,
            &target_dir,
            "alpha.jar",
            false,
        )
        .unwrap();
        assert_eq!(alpha, PlaceOutcome::Installed { overwrote: false });

        let beta = place_mod_file(
            &source_dir.join("beta.jar.disabled"),
            None,
            &target_dir,
            "beta.jar.disabled",
            false,
        )
        .unwrap();
        assert_eq!(beta, PlaceOutcome::Installed { overwrote: true });

        let gamma = place_mod_file(
            &source_dir.join("gamma.jar"),
            None,
            &target_dir,
            "gamma.jar",
            false,
        )
        .unwrap();
        assert_eq!(gamma, PlaceOutcome::Conflict);

        assert_eq!(std::fs::read(source_dir.join("alpha.jar")).unwrap(), b"alpha-v1");
        assert_eq!(std::fs::read(target_dir.join("alpha.jar")).unwrap(), b"alpha-v1");
        assert!(!target_dir.join("beta.jar").exists());
        assert_eq!(std::fs::read(target_dir.join("beta.jar.disabled")).unwrap(), b"beta-v1");
        assert_eq!(std::fs::read(target_dir.join("gamma.jar")).unwrap(), b"gamma-v1");

        let unchanged = place_mod_file(
            &source_dir.join("alpha.jar"),
            None,
            &target_dir,
            "alpha.jar",
            true,
        )
        .unwrap();
        assert_eq!(unchanged, PlaceOutcome::Unchanged);

        let overwritten = place_mod_file(
            &source_dir.join("gamma.jar"),
            None,
            &target_dir,
            "gamma.jar",
            true,
        )
        .unwrap();
        assert_eq!(overwritten, PlaceOutcome::Installed { overwrote: true });
        assert_eq!(std::fs::read(target_dir.join("gamma.jar")).unwrap(), b"gamma-v2");

        let _ = std::fs::remove_dir_all(&paths.root);
    }
}
