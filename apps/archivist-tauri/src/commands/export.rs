use archivist_core::ScreeningState;
use archivist_pipeline::{audit_to_csv, prisma_flow, prisma_mermaid, to_bib, to_csv, to_ris};
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::state::AppState;

async fn included_records(
    pool: &archivist_storage::SqlitePool,
    review_id: Uuid,
    all: bool,
) -> Result<Vec<archivist_core::Record>, String> {
    if all {
        let states = &[
            "TitleInclude", "TitleUncertain",
            "AbstractInclude", "AbstractUncertain",
            "FulltextFetched", "Included",
        ];
        archivist_storage::get_records_by_states(pool, review_id, states)
            .await
            .map_err(|e| e.to_string())
    } else {
        archivist_storage::get_records_by_state(pool, review_id, ScreeningState::Included.as_str())
            .await
            .map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub async fn export_ris(
    state: State<'_, AppState>,
    review_id: String,
    all: bool,
) -> Result<String, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let records = included_records(&pool, uid, all).await?;
    Ok(to_ris(&records))
}

#[tauri::command]
pub async fn export_bib(
    state: State<'_, AppState>,
    review_id: String,
    all: bool,
) -> Result<String, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let records = included_records(&pool, uid, all).await?;
    Ok(to_bib(&records))
}

#[tauri::command]
pub async fn export_csv(
    state: State<'_, AppState>,
    review_id: String,
    all: bool,
) -> Result<String, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let records = included_records(&pool, uid, all).await?;
    Ok(to_csv(&records))
}

#[tauri::command]
pub async fn export_audit(
    state: State<'_, AppState>,
    review_id: String,
) -> Result<String, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let events = archivist_storage::get_screening_events(&pool, uid)
        .await
        .map_err(|e| e.to_string())?;
    Ok(audit_to_csv(&events))
}

#[tauri::command]
pub async fn get_prisma_flow(
    state: State<'_, AppState>,
    review_id: String,
) -> Result<String, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let counts = archivist_storage::count_records_by_state(&pool, uid)
        .await
        .map_err(|e| e.to_string())?;
    Ok(prisma_flow(&counts))
}

#[tauri::command]
pub async fn get_prisma_mermaid(
    state: State<'_, AppState>,
    review_id: String,
) -> Result<String, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let counts = archivist_storage::count_records_by_state(&pool, uid)
        .await
        .map_err(|e| e.to_string())?;
    Ok(prisma_mermaid(&counts))
}

#[tauri::command]
pub async fn save_export_file(
    app: AppHandle,
    content: String,
    filename: String,
) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;

    let path = app.dialog()
        .file()
        .set_file_name(&filename)
        .blocking_save_file();

    if let Some(path) = path {
        std::fs::write(path.to_string(), content).map_err(|e| e.to_string())?;
    }
    Ok(())
}
