use pdf_workspace_core::{Core, workspace::WorkspaceInfo};
use tauri::State;

/// Returns workspace metadata from the already initialized Rust core.
#[tauri::command]
pub fn get_workspace_info(core: State<'_, Core>) -> Result<WorkspaceInfo, String> {
    core.workspace_info().map_err(|error| error.to_string())
}

/// Confirms that the shared core and SQLite database were initialized at startup.
#[tauri::command]
pub fn initialize_workspace(core: State<'_, Core>) -> Result<WorkspaceInfo, String> {
    core.workspace_info().map_err(|error| error.to_string())
}
