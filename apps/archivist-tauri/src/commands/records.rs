use archivist_core::{Record, ScreeningDecision, ScreeningEvent, ScreeningPhase};
use archivist_storage::ScreeningEventLog;
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

#[tauri::command]
pub async fn count_records_by_state(
    state: State<'_, AppState>,
    review_id: String,
) -> Result<Vec<(String, i64)>, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    archivist_storage::count_records_by_state(&pool, uid).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_records_by_state(
    state: State<'_, AppState>,
    review_id: String,
    screening_state: String,
) -> Result<Vec<Record>, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    archivist_storage::get_records_by_state(&pool, uid, &screening_state)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_record_state(
    state: State<'_, AppState>,
    record_id: String,
    new_state: String,
) -> Result<(), String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&record_id).map_err(|e| e.to_string())?;
    archivist_storage::update_record_state(&pool, uid, &new_state)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_screening_events(
    state: State<'_, AppState>,
    review_id: String,
) -> Result<Vec<ScreeningEventLog>, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    archivist_storage::get_screening_events(&pool, uid)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_manual_decision(
    state: State<'_, AppState>,
    record_id: String,
    decision: String,
    rationale: String,
) -> Result<(), String> {
    let pool = state.get_pool()?;
    let record_uid = Uuid::parse_str(&record_id).map_err(|e| e.to_string())?;

    let dec = match decision.to_lowercase().as_str() {
        "include" => ScreeningDecision::Include,
        "exclude" => ScreeningDecision::Exclude,
        _ => ScreeningDecision::Uncertain,
    };

    let new_state = match dec {
        ScreeningDecision::Include => "Included",
        ScreeningDecision::Exclude => "Excluded",
        ScreeningDecision::Uncertain => "AbstractUncertain",
    };

    let event = ScreeningEvent {
        record_id: record_uid,
        phase: ScreeningPhase::Manual,
        decision: dec,
        model: None,
        rationale: if rationale.is_empty() { None } else { Some(rationale) },
    };

    archivist_storage::save_screening_event(&pool, &event)
        .await
        .map_err(|e| e.to_string())?;

    archivist_storage::update_record_state(&pool, record_uid, new_state)
        .await
        .map_err(|e| e.to_string())
}
