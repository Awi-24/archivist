use tauri::{AppHandle, Emitter, State};

use crate::settings::AppSettings;
use crate::state::AppState;

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.get_settings())
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    app: AppHandle,
    settings: AppSettings,
) -> Result<(), String> {
    let old_dir = state.get_settings().project_dir.clone();
    let new_dir = settings.project_dir.clone();

    settings.save().map_err(|e| e.to_string())?;
    *state.settings.lock().unwrap() = settings;

    if old_dir != new_dir {
        // Auto-create subdirectories when project dir changes
        let s2 = state.get_settings();
        for sub in &[&s2.pdf_dir, &s2.log_dir] {
            std::fs::create_dir_all(sub).map_err(|e| e.to_string())?;
        }
        reconnect_db(&state, &new_dir).await?;
        app.emit("db-changed", ()).ok();
    }

    Ok(())
}

#[tauri::command]
pub async fn set_project_dir(
    state: State<'_, AppState>,
    app: AppHandle,
    path: String,
) -> Result<(), String> {
    let mut settings = state.get_settings();
    settings.project_dir = path.clone();
    settings.pdf_dir = format!("{}/pdfs", path);
    settings.log_dir = format!("{}/logs", path);

    // Auto-create subdirectories
    for sub in &[&settings.pdf_dir, &settings.log_dir] {
        std::fs::create_dir_all(sub).map_err(|e| e.to_string())?;
    }

    settings.save().map_err(|e| e.to_string())?;
    *state.settings.lock().unwrap() = settings;

    reconnect_db(&state, &path).await?;
    app.emit("db-changed", ()).ok();
    Ok(())
}

#[tauri::command]
pub async fn pick_directory(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let path = app.dialog().file().blocking_pick_folder();
    Ok(path.map(|p| p.to_string()))
}

async fn reconnect_db(state: &AppState, project_dir: &str) -> Result<(), String> {
    std::fs::create_dir_all(project_dir).map_err(|e| e.to_string())?;
    let db_path = format!("{}/archivist.db", project_dir);
    let pool = archivist_storage::connect(&db_path).await.map_err(|e| e.to_string())?;
    *state.pool.lock().unwrap() = Some(pool);
    Ok(())
}
