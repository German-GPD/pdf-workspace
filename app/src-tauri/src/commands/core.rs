use serde_json::Value;
use tauri::{AppHandle, Manager};

use pdf_workspace_core::{ffi, Core};

/// Executes a validated domain operation through the standalone Rust core.
#[tauri::command]
pub fn core_execute(app: AppHandle, request: Value) -> Result<Value, String> {
    let root = app.path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve application data directory: {error}"))?;
    let core = Core::open(root).map_err(|error| error.to_string())?;
    ffi::execute(&core, request)
}
