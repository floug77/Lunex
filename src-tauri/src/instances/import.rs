
use crate::error::{AppError, Result};
use crate::instances::{
    copy_dir_recursive, ensure_layout, save_instance, Instance, InstanceSettings, LoaderInfo,
};
use crate::loaders::install_loader;
use crate::state::paths::Paths;
use crate::state::AppState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCandidate {
    pub id: String,
    pub name: String,
    pub source: String,
    pub path: String,
    pub game_version: Option<String>,
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    pub icon: Option<String>,
}

fn data_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|base| base.data_dir().to_path_buf())
}

fn home_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|base| base.home_dir().to_path_buf())
}

pub fn scan_candidates() -> Vec<ImportCandidate> {
    let mut result = Vec::new();
    let Some(data) = data_dir() else {
        return result;
    };

    for (source, folder) in [
        ("prism", "PrismLauncher/instances"),
        ("prism", "MultiMC/instances"),
    ] {
        let root = data.join(folder);
        scan_mmc(&root, source, &mut result);
    }
    if let Some(home) = home_dir() {
        scan_mmc(&home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances"), "prism", &mut result);
    }

    for root in [
        data.join("com.modrinth.theseus/profiles"),
        data.join("ModrinthApp/profiles"),
    ] {
        scan_modrinth(&root, &mut result);
    }

    for root in [
        data.join("CurseForge/minecraft/Instances"),
        home_dir().map(|home| home.join("curseforge/minecraft/Instances")).unwrap_or_default(),
    ] {
        scan_curseforge(&root, &mut result);
    }

    let official = data.join(".minecraft");
    if official.is_dir() {
        result.push(ImportCandidate {
            id: format!("official:{}", official.display()),
            name: "Официальный лаунчер (.minecraft)".into(),
            source: "official".into(),
            path: official.to_string_lossy().to_string(),
            game_version: None,
            loader: None,
            loader_version: None,
            icon: None,
        });
    }
    result
}

fn scan_mmc(root: &Path, source: &str, result: &mut Vec<ImportCandidate>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let cfg = dir.join("instance.cfg");
        let pack = dir.join("mmc-pack.json");
        if !cfg.is_file() && !pack.is_file() {
            continue;
        }
        let cfg_values = parse_cfg(&cfg);
        let name = cfg_values
            .get("name")
            .cloned()
            .unwrap_or_else(|| entry.file_name().to_string_lossy().to_string());
        let mut game_version = None;
        let mut loader = None;
        let mut loader_version = None;
        if let Ok(raw) = std::fs::read_to_string(&pack) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(components) = value["components"].as_array() {
                    for component in components {
                        let uid = component["uid"].as_str().unwrap_or_default();
                        let version = component["version"].as_str().unwrap_or_default();
                        if uid == "net.minecraft" {
                            game_version = Some(version.to_string());
                        } else if uid == "net.fabricmc.fabric-loader" {
                            loader = Some("fabric".to_string());
                            loader_version = Some(version.to_string());
                        } else if uid == "org.quiltmc.quilt-loader" {
                            loader = Some("quilt".to_string());
                            loader_version = Some(version.to_string());
                        } else if uid == "net.minecraftforge" {
                            loader = Some("forge".to_string());
                            loader_version = Some(version.to_string());
                        } else if uid == "net.neoforged" {
                            loader = Some("neoforge".to_string());
                            loader_version = Some(version.to_string());
                        }
                    }
                }
            }
        }
        result.push(ImportCandidate {
            id: format!("{source}:{}", dir.display()),
            name,
            source: source.into(),
            path: dir.to_string_lossy().to_string(),
            game_version,
            loader,
            loader_version,
            icon: None,
        });
    }
}

fn parse_cfg(path: &Path) -> std::collections::HashMap<String, String> {
    let mut result = std::collections::HashMap::new();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return result;
    };
    for line in raw.lines() {
        if let Some((key, value)) = line.split_once('=') {
            result.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    result
}

fn scan_modrinth(root: &Path, result: &mut Vec<ImportCandidate>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let profile = dir.join("profile.json");
        if !profile.is_file() {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&profile) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let name = value["name"]
            .as_str()
            .unwrap_or(&entry.file_name().to_string_lossy())
            .to_string();
        result.push(ImportCandidate {
            id: format!("modrinth:{}", dir.display()),
            name,
            source: "modrinth".into(),
            path: dir.to_string_lossy().to_string(),
            game_version: value["game_version"].as_str().map(|s| s.to_string()),
            loader: value["loader"].as_str().map(|s| s.to_string()),
            loader_version: value["loader_version"].as_str().map(|s| s.to_string()),
            icon: None,
        });
    }
}

fn scan_curseforge(root: &Path, result: &mut Vec<ImportCandidate>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let meta = dir.join("minecraftinstance.json");
        if !meta.is_file() {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&meta) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let name = value["name"]
            .as_str()
            .unwrap_or(&entry.file_name().to_string_lossy())
            .to_string();
        let loader_name = value["baseModLoader"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let (loader, loader_version) = loader_name
            .split_once('-')
            .map(|(kind, version)| (Some(kind.to_string()), Some(version.to_string())))
            .unwrap_or((None, None));
        result.push(ImportCandidate {
            id: format!("curseforge:{}", dir.display()),
            name,
            source: "curseforge".into(),
            path: dir.to_string_lossy().to_string(),
            game_version: value["gameVersion"].as_str().map(|s| s.to_string()),
            loader,
            loader_version,
            icon: None,
        });
    }
}

fn find_candidate(id: &str) -> Result<ImportCandidate> {
    scan_candidates()
        .into_iter()
        .find(|candidate| candidate.id == id)
        .ok_or_else(|| AppError::not_found("Сборка другого лаунчера не найдена"))
}

pub async fn import_candidate(
    app: &AppHandle,
    state: &AppState,
    paths: &Paths,
    candidate_id: &str,
    custom_name: Option<&str>,
) -> Result<Instance> {
    let candidate = find_candidate(candidate_id)?;
    let source_path = PathBuf::from(&candidate.path);
    if !source_path.is_dir() {
        return Err(AppError::not_found("Папка сборки больше не существует"));
    }
    let settings = state.settings();

    let mut game_version = candidate.game_version.clone();
    let mut loader = LoaderInfo {
        kind: candidate.loader.clone().unwrap_or_else(|| "vanilla".into()),
        version: candidate.loader_version.clone().unwrap_or_default(),
    };

    if candidate.source == "official" {
        let profile_file = source_path.join("launcher_profiles.json");
        if let Ok(raw) = std::fs::read_to_string(profile_file) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
                let version = value["profiles"]
                    .as_object()
                    .and_then(|profiles| {
                        profiles.values().find_map(|profile| {
                            profile["lastVersionId"].as_str().map(|s| s.to_string())
                        })
                    });
                if game_version.is_none() {
                    game_version = version;
                }
            }
        }
        if game_version.is_none() {
            let manifest = crate::minecraft::manifest::fetch_manifest(&state.client(), paths).await?;
            game_version = Some(manifest.latest.release);
        }
        loader = LoaderInfo::vanilla();
    }

    let game_version = game_version.ok_or_else(|| {
        AppError::new(
            "import_version",
            "Не удалось определить версию Minecraft для этой сборки",
        )
    })?;
    if !loader.is_vanilla() {
        loader.version = crate::loaders::resolve_loader_version(
            &state.client(),
            &loader.kind,
            &game_version,
            &loader.version,
        )
        .await?;
    }

    let mut name = custom_name
        .filter(|name| !name.trim().is_empty())
        .map(|name| name.trim().to_string())
        .unwrap_or(candidate.name.clone());
    let existing = crate::instances::list_instances(paths)?;
    if existing.iter().any(|instance| instance.name == name) {
        name = format!("{name} (импорт)");
    }

    let now = chrono::Utc::now().timestamp();
    let mut instance = Instance {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        icon: None,
        game_version,
        version_id: String::new(),
        loader: loader.clone(),
        group: None,
        created_at: now,
        last_played: None,
        play_time_secs: 0,
        settings: InstanceSettings::from_global(&settings),
    };
    ensure_layout(paths, &instance.id)?;
    let game_dir = instance.game_dir(paths);

    let source_game_dir = match candidate.source.as_str() {
        "prism" => source_path.join(".minecraft"),
        _ => source_path.clone(),
    };
    copy_game_subset(&source_game_dir, &game_dir)?;

    if candidate.source == "prism" {
        let cfg = parse_cfg(&source_path.join("instance.cfg"));
        if let Some(value) = cfg.get("MaxMemAlloc").and_then(|v| v.parse::<u32>().ok()) {
            instance.settings.memory_max_mb = value;
        }
        if let Some(value) = cfg.get("MinMemAlloc").and_then(|v| v.parse::<u32>().ok()) {
            instance.settings.memory_min_mb = value;
        }
        if let Some(java) = cfg.get("JavaPath").filter(|v| !v.is_empty()) {
            instance.settings.java_path = java.clone();
        }
    }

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
    save_instance(paths, &instance)?;
    Ok(instance)
}

pub fn copy_game_subset(source: &Path, target: &Path) -> Result<()> {
    if !source.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(target)?;
    let allowed = [
        "mods",
        "config",
        "defaultconfigs",
        "saves",
        "resourcepacks",
        "shaderpacks",
        "datapacks",
        "screenshots",
        "scripts",
        "kubejs",
    ];
    for entry in allowed {
        let from = source.join(entry);
        if from.is_dir() {
            copy_dir_recursive(&from, &target.join(entry))?;
        }
    }
    for file in ["options.txt", "servers.dat", "optionsshaders.txt", "iris.properties"] {
        let from = source.join(file);
        if from.is_file() {
            let _ = std::fs::copy(&from, target.join(file));
        }
    }
    Ok(())
}
