use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

const LANG_RU: &str = "ru_ru";
const LANG_EN: &str = "en_us";

fn lang_code(language: &str) -> &'static str {
    if language.eq_ignore_ascii_case("en") {
        LANG_EN
    } else {
        LANG_RU
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameOptions {
    pub render_distance: i32,
    pub simulation_distance: i32,
    pub graphics_mode: String,
    pub particles: i32,
    pub clouds: bool,
    pub enable_vsync: bool,
    pub max_fps: i32,
    pub gui_scale: i32,
    pub brightness: f64,
    pub fov: f64,
    pub mipmap_levels: i32,
    #[serde(default)]
    pub has_file: bool,
}

impl Default for GameOptions {
    fn default() -> Self {
        Self {
            render_distance: 12,
            simulation_distance: 12,
            graphics_mode: "fancy".into(),
            particles: 0,
            clouds: true,
            enable_vsync: true,
            max_fps: 120,
            gui_scale: 0,
            brightness: 0.5,
            fov: 70.0,
            mipmap_levels: 4,
            has_file: false,
        }
    }
}

/// Prepares `options.txt` before the game starts.
///
/// The game language follows the launcher language, the narrator is off by
/// default and the accessibility onboarding screen is skipped. Values the
/// player already changed in-game are preserved.
pub fn prepare_options(game_dir: &Path, language: &str) -> Result<()> {
    std::fs::create_dir_all(game_dir)
        .map_err(|e| AppError::io("Не удалось создать папку игры", e))?;

    let path = game_dir.join("options.txt");
    let lang = lang_code(language);
    let existing = std::fs::read_to_string(&path).ok();
    let mut lines: Vec<String> = existing
        .as_deref()
        .map(|raw| raw.lines().map(str::to_string).collect())
        .unwrap_or_default();

    match existing {
        None => {
            lines.push(format!("lang:{lang}"));
            lines.push("narrator:0".into());
            lines.push("onboardAccessibility:false".into());
            lines.push("skipMultiplayerWarning:true".into());
        }
        Some(_) => {
            // The launcher language always wins, so the game follows it.
            upsert(&mut lines, "lang", lang);
            // Seed defaults only when the player has no value yet, so an
            // explicit in-game choice is not overwritten on every launch.
            if !has_key(&lines, "narrator") {
                lines.push("narrator:0".into());
            }
            if !has_key(&lines, "onboardAccessibility") {
                lines.push("onboardAccessibility:false".into());
            }
        }
    }

    let content = format!("{}\n", lines.join("\n"));
    std::fs::write(&path, content)
        .map_err(|e| AppError::io("Не удалось записать options.txt", e))?;
    Ok(())
}

pub fn read_options(game_dir: &Path) -> Result<GameOptions> {
    let path = game_dir.join("options.txt");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Ok(GameOptions::default());
    };
    let mut options = GameOptions::default();
    options.has_file = true;
    for line in raw.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let key = name.trim();
        let value = value.trim();
        match key {
            "renderDistance" => {
                if let Ok(parsed) = value.parse::<i32>() {
                    options.render_distance = parsed.clamp(2, 32);
                }
            }
            "simulationDistance" => {
                if let Ok(parsed) = value.parse::<i32>() {
                    options.simulation_distance = parsed.clamp(5, 32);
                }
            }
            "graphicsMode" => {
                options.graphics_mode = match value.to_ascii_lowercase().as_str() {
                    "0" | "fast" => "fast".into(),
                    "2" | "fabulous" | "fabulous!" => "fabulous".into(),
                    _ => "fancy".into(),
                };
            }
            "particles" => {
                if let Ok(parsed) = value.parse::<i32>() {
                    options.particles = parsed.clamp(0, 2);
                }
            }
            "clouds" => {
                options.clouds = parse_bool(value).unwrap_or(true);
            }
            "enableVsync" => {
                options.enable_vsync = parse_bool(value).unwrap_or(true);
            }
            "maxFps" => {
                if let Ok(parsed) = value.parse::<i32>() {
                    options.max_fps = parsed.clamp(0, 260);
                }
            }
            "guiScale" => {
                if let Ok(parsed) = value.parse::<i32>() {
                    options.gui_scale = parsed.clamp(0, 4);
                }
            }
            "gamma" => {
                if let Ok(parsed) = value.parse::<f64>() {
                    options.brightness = parsed.clamp(0.0, 1.0);
                }
            }
            "fov" => {
                if let Ok(parsed) = value.parse::<f64>() {
                    options.fov = if parsed <= 1.0 {
                        (30.0 + parsed * 80.0).clamp(30.0, 110.0)
                    } else if parsed <= 110.0 {
                        parsed.clamp(30.0, 110.0)
                    } else {
                        70.0
                    };
                }
            }
            "mipmapLevels" => {
                if let Ok(parsed) = value.parse::<i32>() {
                    options.mipmap_levels = parsed.clamp(0, 4);
                }
            }
            _ => {}
        }
    }
    Ok(options)
}

pub fn save_options(
    game_dir: &Path,
    backup_dir: &Path,
    options: &GameOptions,
) -> Result<GameOptions> {
    std::fs::create_dir_all(game_dir)
        .map_err(|e| AppError::io("Не удалось создать папку игры", e))?;
    let path = game_dir.join("options.txt");
    if path.is_file() {
        let _ = backup_options_file(game_dir, backup_dir);
    }
    let existing = std::fs::read_to_string(&path).ok();
    let mut lines: Vec<String> = existing
        .as_deref()
        .map(|raw| raw.lines().map(str::to_string).collect())
        .unwrap_or_default();

    let mut normalized = options.clone();
    normalized.render_distance = normalized.render_distance.clamp(2, 32);
    normalized.simulation_distance = normalized.simulation_distance.clamp(5, 32);
    normalized.graphics_mode = match normalized.graphics_mode.to_ascii_lowercase().as_str() {
        "fast" | "0" => "fast".into(),
        "fabulous" | "2" | "fabulous!" => "fabulous".into(),
        _ => "fancy".into(),
    };
    normalized.particles = normalized.particles.clamp(0, 2);
    normalized.max_fps = normalized.max_fps.clamp(0, 260);
    normalized.gui_scale = normalized.gui_scale.clamp(0, 4);
    normalized.brightness = normalized.brightness.clamp(0.0, 1.0);
    normalized.fov = normalized.fov.clamp(30.0, 110.0);
    normalized.mipmap_levels = normalized.mipmap_levels.clamp(0, 4);
    normalized.has_file = true;

    upsert(&mut lines, "renderDistance", &normalized.render_distance.to_string());
    upsert(
        &mut lines,
        "simulationDistance",
        &normalized.simulation_distance.to_string(),
    );
    let graphics = match normalized.graphics_mode.as_str() {
        "fast" => "0",
        "fabulous" => "2",
        _ => "1",
    };
    upsert(&mut lines, "graphicsMode", graphics);
    upsert(&mut lines, "particles", &normalized.particles.to_string());
    upsert(&mut lines, "clouds", bool_str(normalized.clouds));
    upsert(&mut lines, "enableVsync", bool_str(normalized.enable_vsync));
    upsert(&mut lines, "maxFps", &normalized.max_fps.to_string());
    upsert(&mut lines, "guiScale", &normalized.gui_scale.to_string());
    upsert(&mut lines, "gamma", &format!("{:.2}", normalized.brightness));
    upsert(
        &mut lines,
        "fov",
        &format!("{:.4}", (normalized.fov - 30.0) / 80.0),
    );
    upsert(
        &mut lines,
        "mipmapLevels",
        &normalized.mipmap_levels.to_string(),
    );

    let content = format!("{}\n", lines.join("\n"));
    std::fs::write(&path, content)
        .map_err(|e| AppError::io("Не удалось записать options.txt", e))?;
    Ok(normalized)
}

pub fn backup_options_file(game_dir: &Path, backup_dir: &Path) -> Result<String> {
    let source = game_dir.join("options.txt");
    if !source.is_file() {
        return Err(AppError::not_found("options.txt ещё не создан"));
    }
    std::fs::create_dir_all(backup_dir)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let unique: String = uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(6)
        .collect();
    let target = backup_dir.join(format!("options-{stamp}-{unique}.txt"));
    std::fs::copy(&source, &target)
        .map_err(|e| AppError::io("Не удалось создать резервную копию options.txt", e))?;
    Ok(target.to_string_lossy().to_string())
}

pub fn apply_preset(options: &mut GameOptions, preset: &str) -> Result<()> {
    match preset {
        "performance" => {
            options.render_distance = 6;
            options.simulation_distance = 6;
            options.graphics_mode = "fast".into();
            options.particles = 2;
            options.clouds = false;
            options.enable_vsync = false;
            options.max_fps = 120;
            options.mipmap_levels = 0;
        }
        "balanced" => {
            options.render_distance = 10;
            options.simulation_distance = 10;
            options.graphics_mode = "fancy".into();
            options.particles = 1;
            options.clouds = true;
            options.enable_vsync = true;
            options.max_fps = 120;
            options.mipmap_levels = 4;
        }
        "quality" => {
            options.render_distance = 16;
            options.simulation_distance = 12;
            options.graphics_mode = "fabulous".into();
            options.particles = 0;
            options.clouds = true;
            options.enable_vsync = true;
            options.max_fps = 0;
            options.mipmap_levels = 4;
        }
        other => {
            return Err(AppError::new(
                "options_preset",
                format!("Неизвестный профиль графики: {other}"),
            ));
        }
    }
    Ok(())
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn bool_str(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn has_key(lines: &[String], key: &str) -> bool {
    lines.iter().any(|line| {
        line.split_once(':')
            .map(|(name, _)| name.trim() == key)
            .unwrap_or(false)
    })
}

fn upsert(lines: &mut Vec<String>, key: &str, value: &str) {
    let prefix = format!("{key}:");
    if let Some(line) = lines.iter_mut().find(|line| line.starts_with(&prefix)) {
        *line = format!("{prefix}{value}");
    } else {
        lines.push(format!("{prefix}{value}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_defaults_for_new_instance() {
        let dir = std::env::temp_dir().join(format!("lunex-options-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        prepare_options(&dir, "en").expect("options");
        let raw = std::fs::read_to_string(dir.join("options.txt")).expect("read");
        assert!(raw.contains("lang:en_us"));
        assert!(raw.contains("narrator:0"));
        assert!(raw.contains("onboardAccessibility:false"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_existing_player_choices() {
        let dir = std::env::temp_dir().join(format!("lunex-options-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("options.txt"),
            "lang:ru_ru\nnarrator:2\nonboardAccessibility:true\nfov:0.5\n",
        )
        .expect("write");
        prepare_options(&dir, "en").expect("options");
        let raw = std::fs::read_to_string(dir.join("options.txt")).expect("read");
        assert!(raw.contains("lang:en_us"));
        assert!(raw.contains("narrator:2"));
        assert!(raw.contains("onboardAccessibility:true"));
        assert!(raw.contains("fov:0.5"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_saves_and_preserves_unknown_keys() {
        let dir = std::env::temp_dir().join(format!("lunex-options-edit-{}", std::process::id()));
        let backup = dir.join("backups");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("options.txt"),
            "lang:ru_ru\nrenderDistance:14\ngamma:0.7\nfov:0.5\ncustomKey:keep\n",
        )
        .expect("write");
        let mut options = read_options(&dir).expect("read");
        assert_eq!(options.render_distance, 14);
        assert!((options.brightness - 0.7).abs() < 0.001);
        assert!((options.fov - 70.0).abs() < 0.01);
        apply_preset(&mut options, "performance").expect("preset");
        let saved = save_options(&dir, &backup, &options).expect("save");
        assert_eq!(saved.render_distance, 6);
        let raw = std::fs::read_to_string(dir.join("options.txt")).expect("raw");
        assert!(raw.contains("renderDistance:6"));
        assert!(raw.contains("graphicsMode:0"));
        assert!(raw.contains("customKey:keep"));
        assert!(raw.contains("lang:ru_ru"));
        let backups: Vec<_> = std::fs::read_dir(&backup)
            .expect("backups")
            .flatten()
            .collect();
        assert_eq!(backups.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
