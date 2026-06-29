use archivist_llm::{OllamaProvider, OpenAiCompatProvider};
use archivist_pipeline::{screen_abstracts, screen_fulltext, screen_titles, ScreeningReport};
use archivist_rag::{OllamaEmbedder, OpenAiCompatEmbedder};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::settings::AppSettings;
use crate::state::AppState;

#[derive(Serialize, Clone)]
struct ScreeningProgress {
    current: usize,
    total: usize,
    title: String,
    label: String,
    phase: String,
}

fn make_provider(
    provider: &str,
    url: &str,
    model: &str,
) -> Box<dyn archivist_core::traits::LlmProvider> {
    match provider {
        "openai" => Box::new(OpenAiCompatProvider::new(url, "", model)),
        _ => Box::new(OllamaProvider::new(url, model)),
    }
}

#[tauri::command]
pub async fn run_screen_titles(
    state: State<'_, AppState>,
    app: AppHandle,
    review_id: String,
) -> Result<ScreeningReport, String> {
    let pool = state.get_pool()?;
    let s = state.get_settings();
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let review = get_review(&pool, uid).await?;
    let provider = make_provider(&s.t1_provider, &s.t1_url, &s.t1_model);

    screen_titles(&pool, &review, provider.as_ref(), |current, total, title, label| {
        app.emit("screening-progress", ScreeningProgress {
            current, total,
            title: title.to_string(),
            label: label.to_string(),
            phase: "t1".into(),
        }).ok();
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_screen_abstracts(
    state: State<'_, AppState>,
    app: AppHandle,
    review_id: String,
) -> Result<ScreeningReport, String> {
    let pool = state.get_pool()?;
    let s = state.get_settings();
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let review = get_review(&pool, uid).await?;
    let provider = make_provider(&s.t2_provider, &s.t2_url, &s.t2_model);

    screen_abstracts(&pool, &review, provider.as_ref(), |current, total, title, label| {
        app.emit("screening-progress", ScreeningProgress {
            current, total,
            title: title.to_string(),
            label: label.to_string(),
            phase: "t2".into(),
        }).ok();
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_screen_fulltext(
    state: State<'_, AppState>,
    app: AppHandle,
    review_id: String,
) -> Result<ScreeningReport, String> {
    let pool = state.get_pool()?;
    let s = state.get_settings();
    let uid = Uuid::parse_str(&review_id).map_err(|e| e.to_string())?;
    let review = get_review(&pool, uid).await?;
    let provider = make_provider(&s.t3_provider, &s.t3_url, &s.t3_model);

    let emit = |current: usize, total: usize, title: &str, label: &str| {
        app.emit("screening-progress", ScreeningProgress {
            current, total,
            title: title.to_string(),
            label: label.to_string(),
            phase: "t3".into(),
        }).ok();
    };

    match s.embed_provider.as_str() {
        "openai" => {
            let embedder = OpenAiCompatEmbedder::new(&s.embed_url, &s.embed_model);
            screen_fulltext(&pool, &review, provider.as_ref(), &embedder, emit)
                .await
                .map_err(|e| e.to_string())
        }
        _ => {
            let embedder = OllamaEmbedder::new(&s.embed_url, &s.embed_model);
            screen_fulltext(&pool, &review, provider.as_ref(), &embedder, emit)
                .await
                .map_err(|e| e.to_string())
        }
    }
}

async fn get_review(pool: &archivist_storage::SqlitePool, id: Uuid) -> Result<archivist_core::Review, String> {
    archivist_storage::get_review(pool, id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Review {} not found", id))
}
