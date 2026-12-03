use crate::error::Result;
use crate::media::{self, MediaSnapshot};

#[tauri::command]
pub fn media_status() -> MediaSnapshot {
    media::status()
}

#[tauri::command]
pub fn media_control(action: String) -> Result<()> {
    media::control(&action)
}

#[tauri::command]
pub fn media_set_volume(volume: f32) -> Result<()> {
    media::set_volume(volume)
}

#[tauri::command]
pub fn media_set_muted(muted: bool) -> Result<()> {
    media::set_muted(muted)
}

#[tauri::command]
pub fn media_seek(position_ms: i64) -> Result<()> {
    media::seek(position_ms)
}

#[tauri::command]
pub fn media_select_session(session_id: Option<String>) -> Result<()> {
    media::select_session(session_id)
}

#[tauri::command]
pub fn media_refresh() -> Result<()> {
    media::refresh()
}
