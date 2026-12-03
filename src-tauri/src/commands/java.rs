
use crate::error::Result;
use crate::java::{download_java as download_java_impl, list_java as list_java_impl, JavaInfo};
use crate::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn list_java() -> Result<Vec<JavaInfo>> {
    Ok(list_java_impl().await)
}

#[tauri::command]
pub async fn download_java(
    app: AppHandle,
    state: State<'_, AppState>,
    major: u32,
) -> Result<String> {
    let settings = state.settings();
    let paths = state.paths();
    let java = download_java_impl(&app, &state.client(), &paths, &settings, major).await?;
    Ok(java.to_string_lossy().to_string())
}
