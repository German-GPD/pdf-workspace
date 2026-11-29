mod commands;

use pdf_workspace_core::Core;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_persisted_scope::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let core = Core::open(app_data_dir)?;
            app.manage(core);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::workspace::get_workspace_info,
            commands::workspace::initialize_workspace,
            commands::core::core_execute,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PDF Workspace");
}
