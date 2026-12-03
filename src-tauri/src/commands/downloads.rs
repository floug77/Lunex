
use crate::error::Result;
use crate::state::AppState;
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadStatus {
    pub busy: bool,
    pub labels: Vec<String>,
}

#[tauri::command]
pub fn cancel_downloads(state: State<'_, AppState>) -> Result<()> {
    state.downloads.cancel_all();
    Ok(())
}

#[tauri::command]
pub fn cancel_download(state: State<'_, AppState>, job_id: String) -> Result<()> {
    state.downloads.cancel(&job_id);
    Ok(())
}

#[tauri::command]
pub fn download_status(state: State<'_, AppState>) -> Result<DownloadStatus> {
    Ok(DownloadStatus {
        busy: state.downloads.is_busy(),
        labels: state.downloads.active_labels(),
    })
}
