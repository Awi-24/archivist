use archivist_core::Query;
use archivist_sources::{OpenAlexSource, SemanticScholarSource};
use archivist_core::traits::Source;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::state::AppState;

#[derive(Serialize, Clone)]
pub struct SearchReport {
    pub fetched: usize,
    pub saved: usize,
    pub skipped: usize,
}

#[derive(Serialize, Clone)]
struct SearchProgress {
    fetched: usize,
    total: Option<usize>,
}

#[tauri::command]
pub async fn run_search(
    state: State<'_, AppState>,
    app: AppHandle,
    review_id: String,
    source: String,
    query: String,
    limit: Option<usize>,
    email: Option<String>,
) -> Result<SearchReport, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let limit = limit.unwrap_or(50);

    let polite_email = email.unwrap_or_else(|| {
        state.get_settings().unpaywall_email.clone()
    });

    let q = archivist_storage::create_query(&pool, uid, &source, &query)
        .await
        .map_err(|e| e.to_string())?;

    let records = match source.as_str() {
        "semanticscholar" => {
            let src = SemanticScholarSource::new();
            run_source(&src, &q, limit).await?
        }
        _ => {
            let src = OpenAlexSource::new(&polite_email);
            run_source(&src, &q, limit).await?
        }
    };

    let fetched = records.len();
    let (saved, skipped) = archivist_storage::save_records(&pool, &records)
        .await
        .map_err(|e| e.to_string())?;

    archivist_storage::mark_query_done(&pool, q.id, fetched as i64)
        .await
        .map_err(|e| e.to_string())?;

    Ok(SearchReport { fetched, saved, skipped })
}

async fn run_source(
    src: &dyn Source,
    q: &Query,
    limit: usize,
) -> Result<Vec<archivist_core::Record>, String> {
    let mut records = src.search(q).await.map_err(|e| e.to_string())?;
    records.truncate(limit);
    Ok(records)
}
