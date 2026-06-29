mod commands;
mod settings;
mod state;

use settings::AppSettings;
use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let default_settings = AppSettings::default();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .manage(AppState::new(default_settings))
        .invoke_handler(tauri::generate_handler![
            // settings
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::set_project_dir,
            commands::settings::pick_directory,
            // reviews
            commands::reviews::list_reviews,
            commands::reviews::create_review,
            commands::reviews::get_review,
            // records
            commands::records::count_records_by_state,
            commands::records::get_records_by_state,
            commands::records::update_record_state,
            commands::records::get_screening_events,
            commands::records::save_manual_decision,
            // search
            commands::search::run_search,
            // screening
            commands::screening::run_screen_titles,
            commands::screening::run_screen_abstracts,
            commands::screening::run_screen_fulltext,
            // fetch & index
            commands::fetch::run_fetch_pdfs,
            commands::fetch::run_index_pdfs,
            commands::fetch::get_downloaded_pdfs,
            // export
            commands::export::export_ris,
            commands::export::export_bib,
            commands::export::export_csv,
            commands::export::export_audit,
            commands::export::get_prisma_flow,
            commands::export::get_prisma_mermaid,
            commands::export::save_export_file,
            // chat
            commands::chat::chat_completion,
            // models
            commands::models::list_models,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
