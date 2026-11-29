use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const WORKSPACE_DIRECTORIES: [&str; 4] = ["library", "annotations", "backups", "cache"];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDirectory {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    pub app_version: &'static str,
    pub platform: &'static str,
    pub app_data_dir: String,
    pub directories: Vec<WorkspaceDirectory>,
}

fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve application data directory: {error}"))
}

fn workspace_info_from(root: PathBuf) -> WorkspaceInfo {
    let directories = WORKSPACE_DIRECTORIES
        .iter()
        .map(|name| WorkspaceDirectory {
            name: (*name).to_string(),
            path: root.join(name).to_string_lossy().into_owned(),
        })
        .collect();

    WorkspaceInfo {
        app_version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        app_data_dir: root.to_string_lossy().into_owned(),
        directories,
    }
}

/// Returns the canonical application data paths without creating or modifying files.
pub fn get_info(app: &AppHandle) -> Result<WorkspaceInfo, String> {
    Ok(workspace_info_from(app_data_dir(app)?))
}

/// Creates only the known application-owned directories under Tauri's app-data location.
/// No user-provided path is accepted by this operation.
pub fn initialize(app: &AppHandle) -> Result<WorkspaceInfo, String> {
    let root = app_data_dir(app)?;

    fs::create_dir_all(&root)
        .map_err(|error| format!("Could not create application data directory: {error}"))?;

    for name in WORKSPACE_DIRECTORIES {
        fs::create_dir_all(root.join(name))
            .map_err(|error| format!("Could not initialize '{name}' storage: {error}"))?;
    }

    Ok(workspace_info_from(root))
}
