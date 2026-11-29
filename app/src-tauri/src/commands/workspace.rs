use tauri::{AppHandle, Manager};

use pdf_workspace_core::workspace::{self, WorkspaceInfo};

fn app_data_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve application data directory: {error}"))
}

/// Returns application metadata and paths reserved for local workspace data.
#[tauri::command]
pub fn get_workspace_info(app: AppHandle) -> Result<WorkspaceInfo, String> {
    let root = app_data_dir(&app)?;
    Ok(workspace::get_info(root))
}

/// Creates app-owned local storage directories. Safe to call more than once.
#[tauri::command]
pub fn initialize_workspace(app: AppHandle) -> Result<WorkspaceInfo, String> {
    let root = app_data_dir(&app)?;
    workspace::initialize(root)
}
