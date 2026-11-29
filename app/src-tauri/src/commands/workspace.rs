use tauri::AppHandle;

use crate::core::workspace::{self, WorkspaceInfo};

/// Returns application metadata and the paths reserved for local workspace data.
#[tauri::command]
pub fn get_workspace_info(app: AppHandle) -> Result<WorkspaceInfo, String> {
    workspace::get_info(&app)
}

/// Creates the app-owned local storage directories. Safe to call more than once.
#[tauri::command]
pub fn initialize_workspace(app: AppHandle) -> Result<WorkspaceInfo, String> {
    workspace::initialize(&app)
}
