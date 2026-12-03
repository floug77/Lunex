
use crate::error::{AppError, Result};
use base64::Engine;
use serde::Serialize;

const MOJANG_PROFILE_URL: &str = "https://api.mojang.com/users/profiles/minecraft";
const MOJANG_SESSION_URL: &str = "https://sessionserver.mojang.com/session/minecraft/profile";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinLookup {
    pub name: String,
    pub found: bool,
    pub skin_data_url: Option<String>,
    pub model: Option<String>,
    pub message: Option<String>,
}

fn no_skin(name: &str, message: &str) -> SkinLookup {
    SkinLookup {
        name: name.to_string(),
        found: true,
        skin_data_url: None,
        model: None,
        message: Some(message.to_string()),
    }
}

fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.chars().count())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub async fn lookup_skin(http: &reqwest::Client, name: &str) -> Result<SkinLookup> {
    let name = name.trim();
    if !valid_name(name) {
        return Err(AppError::new(
            "skin_name",
            "Ник должен быть длиной 3–16 символов: латиница, цифры и подчёркивание.",
        ));
    }

    let response = http
        .get(format!("{MOJANG_PROFILE_URL}/{name}"))
        .send()
        .await
        .map_err(|e| AppError::http("Mojang недоступен", e))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(SkinLookup {
            name: name.to_string(),
            found: false,
            skin_data_url: None,
            model: None,
            message: Some("Профиль с таким ником не найден".into()),
        });
    }
    if !response.status().is_success() {
        return Err(AppError::new(
            "skin_lookup",
            format!("Mojang недоступен (HTTP {})", response.status()),
        ));
    }
    let profile: serde_json::Value = response.json().await?;
    let id = profile["id"]
        .as_str()
        .unwrap_or_default()
        .replace('-', "");
    if id.is_empty() {
        return Ok(SkinLookup {
            name: name.to_string(),
            found: false,
            skin_data_url: None,
            model: None,
            message: Some("Профиль не найден".into()),
        });
    }

    let response = http
        .get(format!("{MOJANG_SESSION_URL}/{id}"))
        .query(&[("unsigned", "false")])
        .send()
        .await
        .map_err(|e| AppError::http("Сервер скинов Mojang недоступен", e))?;
    if !response.status().is_success() {
        return Ok(no_skin(name, "У игрока нет загруженного скина — в игре будет стандартный"));
    }
    let value: serde_json::Value = response.json().await?;
    let textures_property = value["properties"]
        .as_array()
        .and_then(|props| {
            props
                .iter()
                .find(|prop| prop["name"].as_str() == Some("textures"))
        })
        .and_then(|prop| prop["value"].as_str());
    let Some(encoded) = textures_property else {
        return Ok(no_skin(name, "У игрока нет загруженного скина — в игре будет стандартный"));
    };
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|e| AppError::new("skin_lookup", format!("Не удалось разобрать текстуры: {e}")))?;
    let textures: serde_json::Value = serde_json::from_slice(&decoded)
        .map_err(|e| AppError::new("skin_lookup", format!("Не удалось разобрать текстуры: {e}")))?;

    let Some(skin_url) = textures["textures"]["SKIN"]["url"]
        .as_str()
        .map(str::to_string)
    else {
        return Ok(no_skin(name, "У игрока нет загруженного скина — в игре будет стандартный"));
    };
    let model = textures["textures"]["SKIN"]["metadata"]["model"]
        .as_str()
        .map(str::to_string);

    let bytes = http
        .get(&skin_url)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| AppError::http("Не удалось скачать скин", e))?
        .bytes()
        .await
        .map_err(|e| AppError::http("Не удалось скачать скин", e))?;

    Ok(SkinLookup {
        name: name.to_string(),
        found: true,
        skin_data_url: Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        )),
        model: Some(model.unwrap_or_else(|| "classic".into())),
        message: None,
    })
}

pub fn decode_skin_data_url(data_url: &str) -> Result<Vec<u8>> {
    let encoded = data_url
        .split_once(',')
        .map(|(_, tail)| tail)
        .unwrap_or(data_url);
    base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|e| AppError::new("skin_format", format!("Некорректный скин: {e}")))
}
