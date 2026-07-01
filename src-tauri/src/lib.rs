mod agent;
mod commands;
mod llm;
mod pipeline;
pub mod pipeline_harness;
mod project;
mod rag;
pub mod sources;
mod state;
mod storage;

use state::{AppState, AskUserRegistry};
use tauri::Manager;

#[tauri::command]
fn health_check() -> String {
    "ok".into()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_dir = app.path().app_data_dir().expect("app data dir");
            std::fs::create_dir_all(&app_dir)?;
            let db_path = app_dir.join("archivist.db");

            let pool = tauri::async_runtime::block_on(storage::init_pool(&db_path))
                .expect("failed to init database");

            app.manage(AppState {
                db: pool,
                ask_user: AskUserRegistry::new(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            health_check,
            commands::normalize_project_path,
            commands::create_project,
            commands::ensure_project_scaffold,
            commands::clear_project,
            commands::create_session,
            commands::list_sessions,
            commands::delete_session,
            commands::rename_session,
            commands::get_session,
            commands::cmd_list_messages,
            commands::list_papers,
            commands::cmd_get_setting,
            commands::cmd_set_setting,
            commands::cmd_search_papers,
            commands::run_turn,
            commands::submit_ask_user_response,
            commands::restore_checkpoint,
            commands::cmd_list_providers,
            commands::cmd_set_provider,
            commands::cmd_test_provider,
            commands::cmd_list_models,
            commands::cmd_get_literature_api_status,
            commands::cmd_set_literature_api_keys,
            commands::list_pipeline_logs,
            commands::read_pipeline_log,
            commands::list_project_files,
            commands::open_project_file,
            commands::list_pair_review,
            commands::count_pair_review_pending,
            commands::set_human_screening_decision,
            commands::open_pair_review_window,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
