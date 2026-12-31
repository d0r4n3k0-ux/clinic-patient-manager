pub mod commands;
pub mod db;
pub mod domain;
pub mod merge;
pub mod repo;
pub mod storage;

use commands::{close_storage_session, AppState, SessionService};
use tauri::{Manager, RunEvent, WindowEvent};

fn resolve_computer_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "PC".to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("clinic-patient-manager"));
            let computer_name = resolve_computer_name();
            let pid = std::process::id();
            app.manage(AppState::new(SessionService::new(
                config_dir,
                computer_name,
                pid,
            )));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::init_storage,
            commands::select_data_dir,
            commands::get_storage_status,
            commands::list_patients,
            commands::get_patient_detail,
            commands::create_patient,
            commands::update_patient,
            commands::delete_patient,
            commands::create_visit,
            commands::update_visit,
            commands::delete_visit,
            commands::suggest_addresses,
            commands::suggest_drugs,
            commands::preview_age,
            commands::preview_conflict_merge,
            commands::apply_conflict_merge,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if matches!(
                event,
                RunEvent::Exit
                    | RunEvent::WindowEvent {
                        event: WindowEvent::Destroyed,
                        ..
                    }
            ) {
                close_storage_session(app_handle.state::<AppState>().inner());
            }
        });
}
