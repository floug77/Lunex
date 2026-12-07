
use crate::error::{AppError, Result};
use crate::state::db::AccountRecord;
use regex::Regex;
use std::sync::OnceLock;

pub fn username_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r"^[A-Za-z0-9_]{3,16}$").expect("валидное регулярное выражение"))
}

pub fn validate_username(username: &str) -> Result<()> {
    let trimmed = username.trim();
    if trimmed.len() < 3 {
        return Err(AppError::new(
            "username_short",
            "Ник должен содержать минимум 3 символа",
        ));
    }
    if trimmed.len() > 16 {
        return Err(AppError::new(
            "username_long",
            "Ник должен содержать не больше 16 символов",
        ));
    }
    if !username_regex().is_match(trimmed) {
        return Err(AppError::new(
            "username_invalid",
            "Ник может содержать только латинские буквы, цифры и подчёркивание",
        ));
    }
    Ok(())
}

pub fn offline_uuid(username: &str) -> String {
    let digest = md5::compute(format!("OfflinePlayer:{username}").as_bytes());
    let mut bytes = digest.0;
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

pub fn normalize_uuid(uuid: &str) -> String {
    let clean: String = uuid.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.len() != 32 {
        return uuid.to_string();
    }
    format!(
        "{}-{}-{}-{}-{}",
        &clean[0..8],
        &clean[8..12],
        &clean[12..16],
        &clean[16..20],
        &clean[20..32]
    )
}

pub fn create_offline_account(username: &str) -> Result<AccountRecord> {
    let username = username.trim().to_string();
    validate_username(&username)?;
    let uuid = offline_uuid(&username);
    let now = chrono::Utc::now().timestamp();
    Ok(AccountRecord {
        id: format!("offline:{uuid}"),
        username,
        uuid,
        kind: "offline".into(),
        skin_model: "classic".into(),
        created_at: now,
        last_used: now,
        lunex_account_id: None,
    })
}
