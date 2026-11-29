use serde_json::Value;
use tauri::State;

use pdf_workspace_core::{ffi, Core};

/// Executes a domain operation against the application's shared Rust core instance.
#[tauri::command]
pub fn core_execute(core: State<'_, Core>, request: Value) -> Result<Value, String> {
    ffi::execute(&core, request)
}
