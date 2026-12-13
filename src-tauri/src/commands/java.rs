
use crate::error::Result;
use crate::java::{
    delete_runtime_java as delete_runtime_impl, download_java as download_java_impl,
    list_java as list_java_impl, list_runtime_java as list_runtime_impl,
    verify_runtime_java as verify_runtime_impl, JavaInfo, RuntimeJava,
};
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

#[tauri::command]
pub async fn list_runtime_java(state: State<'_, AppState>) -> Result<Vec<RuntimeJava>> {
    let paths = state.paths();
    Ok(list_runtime_impl(&paths).await)
}

#[tauri::command]
pub fn delete_runtime_java(state: State<'_, AppState>, major: u32) -> Result<()> {
    let paths = state.paths();
    delete_runtime_impl(&paths, major)
}

#[tauri::command]
pub async fn verify_runtime_java(
    state: State<'_, AppState>,
    major: u32,
) -> Result<Option<JavaInfo>> {
    let paths = state.paths();
    Ok(verify_runtime_impl(&paths, major).await)
}
