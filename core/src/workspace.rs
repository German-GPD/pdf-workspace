use serde::Serialize;
use std::fs;
use std::path::PathBuf;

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
    pub core_version: &'static str,
    pub platform: &'static str,
    pub app_data_dir: String,
    pub directories: Vec<WorkspaceDirectory>,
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
        core_version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        app_data_dir: root.to_string_lossy().into_owned(),
        directories,
    }
}

/// Returns canonical application data paths without creating or modifying files.
pub fn get_info(root: PathBuf) -> WorkspaceInfo {
    workspace_info_from(root)
}

/// Creates only known application-owned directories under the supplied app-data root.
/// The desktop adapter is responsible for resolving this root; no arbitrary user path is accepted.
pub fn initialize(root: PathBuf) -> Result<WorkspaceInfo, String> {
    fs::create_dir_all(&root)
        .map_err(|error| format!("Could not create application data directory: {error}"))?;

    for name in WORKSPACE_DIRECTORIES {
        fs::create_dir_all(root.join(name))
            .map_err(|error| format!("Could not initialize '{name}' storage: {error}"))?;
    }

    Ok(workspace_info_from(root))
}
