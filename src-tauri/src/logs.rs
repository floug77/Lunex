
use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashHint {
    pub code: String,
    pub title: String,
    pub message: String,
}

pub fn analyze(lines: &[String]) -> Vec<CrashHint> {
    let text = lines.join("\n");
    let mut hints: Vec<CrashHint> = Vec::new();
    let mut push = |code: &str, title: &str, message: &str| {
        if !hints.iter().any(|h| h.code == code) {
            hints.push(CrashHint {
                code: code.into(),
                title: title.into(),
                message: message.into(),
            });
        }
    };

    if text.contains("java.lang.OutOfMemoryError")
        || text.contains("Java heap space")
        || text.contains("GC overhead limit exceeded")
    {
        push(
            "out_of_memory",
            "Не хватает оперативной памяти",
            "Увеличьте максимальный объём RAM в настройках сборки. Для модпаков обычно нужно 4–8 ГБ. Также проверьте, что разрядность Java совпадает с системой.",
        );
    }

    if text.contains("UnsupportedClassVersionError")
        || text.contains("has been compiled by a more recent version of the Java Runtime")
    {
        push(
            "wrong_java",
            "Неподходящая версия Java",
            "Эта сборка требует другую Java. Выберите Java в настройках сборки или нажмите «Скачать нужную Java».",
        );
    }

    if text.contains("Incompatible mod set")
        || text.contains("Missing or unsupported mandatory dependencies")
        || text.contains("Mod resolution failed")
        || text.contains("Incompatible mods found")
        || text.contains("duplicate mod")
        || text.contains("Duplicate mods")
    {
        push(
            "mod_conflict",
            "Конфликт модов",
            "Моды несовместимы друг с другом или отсутствует обязательная зависимость. Откройте вкладку «Моды», включите проверку обновлений и удалите конфликтующий мод.",
        );
    }

    if text.contains("NoClassDefFoundError")
        || text.contains("NoSuchMethodError")
        || text.contains("ClassNotFoundException")
        || text.contains("NoSuchFieldError")
    {
        push(
            "missing_dependency",
            "Не хватает библиотеки или зависимости",
            "Скорее всего, установлен мод без обязательной зависимости или мод собран для другой версии игры. Проверьте список модов и их зависимости.",
        );
    }

    if text.contains("GLFW error")
        || text.contains("Pixel format not accelerated")
        || text.contains("Failed to create window")
        || text.contains("OpenGL")
    {
        push(
            "graphics",
            "Проблема с графикой",
            "Обновите драйверы видеокарты. На Linux проверьте установку OpenGL-драйверов. Если используете шейдеры, попробуйте отключить их.",
        );
    }

    if text.contains("Could not find or load main class")
        || text.contains("Unable to access jarfile")
        || text.contains("Error: Unable to access jarfile")
    {
        push(
            "corrupt_install",
            "Повреждена установка версии",
            "Файлы версии повреждены. Нажмите «Проверить целостность» в настройках сборки или переустановите версию.",
        );
    }

    if text.contains("java.lang.IllegalAccessError") || text.contains("mixin apply failed") {
        push(
            "mod_conflict",
            "Ошибка Mixin / конфликт модов",
            "Мод несовместим с этой версией игры или загрузчиком. Удалите недавно добавленные моды и попробуйте снова.",
        );
    }

    if text.contains("Address already in use") || text.contains("Failed to bind to port") {
        push(
            "port_in_use",
            "Порт занят",
            "Закройте другой экземпляр игры или программу, использующую тот же порт, и запустите снова.",
        );
    }

    if text.contains("Authentication servers are down") || text.contains("Failed to verify username") {
        push(
            "auth_server",
            "Сервер авторизации недоступен",
            "Серверы Mojang временно недоступны либо аккаунт недействителен. Попробуйте позже или войдите заново.",
        );
    }

    if hints.is_empty() && (text.contains("The game crashed") || text.contains("Exception in thread")) {
        hints.push(CrashHint {
            code: "unknown".into(),
            title: "Игра завершилась с ошибкой".into(),
            message: "Точная причина не распознана. Откройте лог и нажмите «Загрузить на mclo.gs», чтобы получить ссылку для помощи.".into(),
        });
    }
    hints
}

pub fn read_last_lines(path: &Path, count: usize) -> Result<Vec<String>> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| AppError::io(format!("Не удалось прочитать {}", path.display()), e))?;
    let mut lines: VecDeque<String> = VecDeque::with_capacity(count);
    for line in content.lines() {
        if lines.len() >= count {
            lines.pop_front();
        }
        lines.push_back(line.to_string());
    }
    Ok(lines.into_iter().collect())
}

pub fn latest_crash_report(game_dir: &Path) -> Option<PathBuf> {
    let dir = game_dir.join("crash-reports");
    let entries = std::fs::read_dir(dir).ok()?;
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .max_by_key(|path| {
            std::fs::metadata(path)
                .and_then(|meta| meta.modified())
                .ok()
        })
}

pub async fn upload_to_mclogs(http: &reqwest::Client, content: &str) -> Result<String> {
    let params = [("content", content)];
    let response = http
        .post("https://api.mclo.gs/1/log")
        .form(&params)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось отправить лог на mclo.gs", e))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "mclogs",
            format!("mclo.gs вернул HTTP {}", response.status()),
        ));
    }
    let json: serde_json::Value = response.json().await?;
    if json["success"].as_bool() == Some(true) {
        json["url"]
            .as_str()
            .map(|url| url.to_string())
            .ok_or_else(|| AppError::new("mclogs", "mclo.gs не вернул ссылку"))
    } else {
        Err(AppError::new(
            "mclogs",
            json["error"]
                .as_str()
                .unwrap_or("Не удалось загрузить лог на mclo.gs")
                .to_string(),
        ))
    }
}

pub fn line_level(line: &str) -> &'static str {
    let upper = line.to_uppercase();
    if upper.contains("/ERROR]") || upper.contains(" ERROR ") || upper.starts_with("ERROR") || upper.contains("SEVERE") {
        "error"
    } else if upper.contains("/WARN]") || upper.contains(" WARN ") || upper.starts_with("WARN") {
        "warn"
    } else if upper.contains("/DEBUG]") || upper.contains(" DEBUG ") || upper.contains("TRACE") {
        "debug"
    } else if upper.contains("STDERR") {
        "error"
    } else {
        "info"
    }
}
