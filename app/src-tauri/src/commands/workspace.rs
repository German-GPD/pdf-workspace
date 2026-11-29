use tauri::{AppHandle, Manager};

use pdf_workspace_core::{Core, workspace::WorkspaceInfo};

fn app_data_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve application data directory: {error}"))
}

/// Opens the core database, applies migrations, and returns workspace metadata.
#[tauri::command]
pub fn get_workspace_info(app: AppHandle) -> Result<WorkspaceInfo, String> {
    let root = app_data_dir(&app)?;
    let core = Core::open(root).map_err(|error| error.to_string())?;
    core.workspace_info().map_err(|error| error.to_string())
}

/// Initializes app-owned storage and the SQLite database. Safe to call repeatedly.
#[tauri::command]
pub fn initialize_workspace(app: AppHandle) -> Result<WorkspaceInfo, String> {
    get_workspace_info(app)
}
