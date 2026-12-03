use crate::error::{AppError, Result};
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
}
