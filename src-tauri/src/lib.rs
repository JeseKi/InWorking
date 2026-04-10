mod codex;
mod commands;
mod models;
mod storage;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard_state,
            commands::get_workspace_definitions,
            commands::save_workspace_definitions,
            commands::enter_focus_mode,
            commands::exit_focus_mode
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
