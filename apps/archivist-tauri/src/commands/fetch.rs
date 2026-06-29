use archivist_pipeline::{fetch_pdfs, index_pdfs, FetchReport, IndexReport};
use archivist_rag::{OllamaEmbedder, OpenAiCompatEmbedder};
use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::state::AppState;

#[derive(Serialize, Clone)]
struct FetchProgress {
    current: usize,
    total: usize,
    title: String,
    status: String,
}

#[derive(Serialize, Clone)]
struct IndexProgress {
    current: usize,
    total: usize,
    path: String,
    status: String,
}

#[derive(Serialize, Clone)]
pub struct PdfEntry {
    pub record_id: String,
    pub record_title: String,
    pub local_path: String,
    pub status: String,
}

#[tauri::command]
pub async fn run_fetch_pdfs(
    state: State<'_, AppState>,
    app: AppHandle,
    review_id: String,
) -> Result<FetchReport, String> {
    let pool = state.get_pool()?;
    let s = state.get_settings();
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let review = get_review(&pool, uid).await?;

    if s.unpaywall_email.is_empty() {
        return Err("Unpaywall email not configured. Set it in Settings.".to_string());
    }

    let pdf_dir = Path::new(&s.pdf_dir);
    tokio::fs::create_dir_all(pdf_dir)
        .await
        .map_err(|e| e.to_string())?;

    fetch_pdfs(&pool, &review, &s.unpaywall_email, pdf_dir, |current, total, title, status| {
        app.emit("fetch-progress", FetchProgress {
            current, total,
            title: title.to_string(),
            status: status.to_string(),
        }).ok();
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_index_pdfs(
    state: State<'_, AppState>,
    app: AppHandle,
    review_id: String,
) -> Result<IndexReport, String> {
    let pool = state.get_pool()?;
    let s = state.get_settings();
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let review = get_review(&pool, uid).await?;

    let emit = |current: usize, total: usize, path: &str, status: &str| {
        app.emit("index-progress", IndexProgress {
            current, total,
            path: path.to_string(),
            status: status.to_string(),
        }).ok();
    };

    match s.embed_provider.as_str() {
        "openai" => {
            let embedder = OpenAiCompatEmbedder::new(&s.embed_url, &s.embed_model);
            index_pdfs(&pool, &review, &embedder, emit).await.map_err(|e| e.to_string())
        }
        _ => {
            let embedder = OllamaEmbedder::new(&s.embed_url, &s.embed_model);
            index_pdfs(&pool, &review, &embedder, emit).await.map_err(|e| e.to_string())
        }
    }
}

#[tauri::command]
pub async fn get_downloaded_pdfs(
    state: State<'_, AppState>,
    review_id: String,
) -> Result<Vec<PdfEntry>, String> {
    let pool = state.get_pool()?;
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let raw = archivist_storage::get_downloaded_pdfs(&pool, uid)
        .await
        .map_err(|e| e.to_string())?;

    // raw is Vec<(Uuid, String)> = (record_id, local_path)
    // We need record title too — fetch separately
    let mut entries = Vec::with_capacity(raw.len());
    for (record_id, local_path) in raw {
        let records = archivist_storage::get_records_by_state(&pool, uid, "FulltextFetched")
            .await
            .unwrap_or_default();
        let title = records.iter()
            .find(|r| r.id == record_id)
            .map(|r| r.title.clone())
            .unwrap_or_else(|| record_id.to_string());
        entries.push(PdfEntry {
            record_id: record_id.to_string(),
            record_title: title,
            local_path,
            status: "downloaded".into(),
        });
    }
    Ok(entries)
}

async fn get_review(pool: &archivist_storage::SqlitePool, id: Uuid) -> Result<archivist_core::Review, String> {
    archivist_storage::get_review(pool, id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Review {} not found", id))
}
