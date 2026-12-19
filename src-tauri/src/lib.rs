pub mod commands;
pub mod core;

use crate::commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::from_default_data_dir();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::scan_directory,
            commands::preview_plan,
            commands::start_rename,
            commands::cancel_operation,
            commands::undo_last_batch,
            commands::get_undo_availability,
            commands::check_recovery_journal,
            commands::recover_interrupted_batch,
            commands::dismiss_recovery_journal,
            commands::load_settings,
            commands::save_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Renamify");
}
