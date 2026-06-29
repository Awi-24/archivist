use archivist_core::{NewReview, Review};
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

#[tauri::command]
pub async fn list_reviews(state: State<'_, AppState>) -> Result<Vec<Review>, String> {
    let pool = state.get_pool()?;
    archivist_storage::list_reviews(&pool).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_review(
    state: State<'_, AppState>,
    title: String,
    question: String,
    inclusion: Vec<String>,
    exclusion: Vec<String>,
) -> Result<Review, String> {
    let pool = state.get_pool()?;
    let new = NewReview {
        title,
        research_question: question,
        inclusion_criteria: inclusion,
        exclusion_criteria: exclusion,
    };
    archivist_storage::create_review(&pool, &new).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_review(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<Review>, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    archivist_storage::get_review(&pool, uid).await.map_err(|e| e.to_string())
}
