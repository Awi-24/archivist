use futures::StreamExt;
use tauri::{ipc::Channel, Manager, State};

use std::path::Path;

use crate::agent::{self, AgentEvent};
use crate::llm::{registry::{ProviderInfo, ProviderRegistry}, ChatMessage, Delta, MessageContent, Role};
use crate::project;
use crate::sources::{self, credentials::LiteratureApiStatus};
use crate::state::AppState;
use crate::storage::{models::*, queries};

type CmdResult<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    e.to_string()
}

#[tauri::command]
pub fn normalize_project_path(path: String) -> CmdResult<String> {
    Ok(project::resolve_project_dir(&path)
        .map_err(err)?
        .to_string_lossy()
        .into_owned())
}

#[tauri::command]
pub async fn create_project(parent_dir: String, project_name: String) -> CmdResult<String> {
    let project = project::create_project_folder(&parent_dir, &project_name).map_err(err)?;
    Ok(project.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn ensure_project_scaffold(project_dir: String) -> CmdResult<String> {
    let resolved = project::resolve_project_dir(&project_dir).map_err(err)?;
    project::ensure_scaffold(&resolved).map_err(err)?;
    Ok(resolved.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn clear_project(state: State<'_, AppState>, project_dir: String) -> CmdResult<()> {
    let resolved = project::resolve_project_dir(&project_dir).map_err(err)?;
    let norm = resolved.to_string_lossy().into_owned();
    queries::delete_reviews_for_project(&state.db, &norm)
        .await
        .map_err(err)?;
    project::reset_archivist(&resolved).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn create_session(
    state: State<'_, AppState>,
    name: String,
    project_dir: String,
    parent_review_id: Option<String>,
    focus_note: Option<String>,
) -> CmdResult<Review> {
    let norm = project::resolve_project_dir(&project_dir)
        .map_err(err)?
        .to_string_lossy()
        .into_owned();
    project::ensure_scaffold(Path::new(&norm)).map_err(err)?;
    let review = queries::create_review(
        &state.db,
        &name,
        &norm,
        parent_review_id.as_deref(),
        focus_note.as_deref(),
    )
    .await
    .map_err(err)?;
    project::register_review(Path::new(&norm), &review.id).map_err(err)?;
    queries::sync_project_context(&state.db, &norm).await.ok();
    Ok(review)
}

#[tauri::command]
pub async fn list_sessions(
    state: State<'_, AppState>,
    project_dir: Option<String>,
) -> CmdResult<Vec<Review>> {
    match project_dir.filter(|d| !d.trim().is_empty()) {
        Some(dir) => queries::list_reviews_for_project(&state.db, &dir)
            .await
            .map_err(err),
        None => Ok(vec![]),
    }
}

#[tauri::command]
pub async fn delete_session(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let project_dir = if let Some(review) = queries::get_review(&state.db, &id).await.map_err(err)? {
        project::unregister_review(Path::new(&review.project_dir), &id).ok();
        Some(review.project_dir)
    } else {
        None
    };
    queries::delete_review(&state.db, &id).await.map_err(err)?;
    if let Some(dir) = project_dir {
        queries::sync_project_context(&state.db, &dir).await.ok();
    }
    Ok(())
}

#[tauri::command]
pub async fn get_session(state: State<'_, AppState>, id: String) -> CmdResult<Option<Review>> {
    let review = queries::get_review(&state.db, &id).await.map_err(err)?;
    if let Some(r) = review {
        let repaired = queries::repair_review_project_dir(&state.db, &r)
            .await
            .map_err(err)?;
        project::ensure_scaffold(Path::new(&repaired.project_dir)).map_err(err)?;
        return Ok(Some(repaired));
    }
    Ok(None)
}

#[tauri::command]
pub async fn cmd_list_messages(
    state: State<'_, AppState>,
    review_id: String,
) -> CmdResult<Vec<Message>> {
    queries::list_messages(&state.db, &review_id)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn list_papers(
    state: State<'_, AppState>,
    review_id: String,
    state_filter: Option<String>,
) -> CmdResult<Vec<Paper>> {
    queries::get_papers_by_state(&state.db, &review_id, state_filter.as_deref())
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn cmd_get_setting(
    state: State<'_, AppState>,
    key: String,
) -> CmdResult<Option<String>> {
    queries::get_setting(&state.db, &key).await.map_err(err)
}

#[tauri::command]
pub async fn cmd_set_setting(
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> CmdResult<()> {
    queries::set_setting(&state.db, &key, &value)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn run_turn(
    state: State<'_, AppState>,
    review_id: String,
    user_text: String,
    tier: Option<String>,
    on_event: Channel<AgentEvent>,
) -> CmdResult<String> {
    let tier = tier.as_deref().unwrap_or("t3");
    agent::run_turn(&state, &review_id, user_text, tier, &on_event)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn submit_ask_user_response(
    state: State<'_, AppState>,
    prompt_id: String,
    answer: String,
) -> CmdResult<bool> {
    Ok(state.ask_user.resolve(&prompt_id, answer))
}

#[tauri::command]
pub async fn restore_checkpoint(
    state: State<'_, AppState>,
    checkpoint_id: String,
) -> CmdResult<Checkpoint> {
    queries::get_checkpoint(&state.db, &checkpoint_id)
        .await
        .map_err(err)?
        .ok_or_else(|| "checkpoint not found".to_string())
}

/// Direct search command — usable from frontend without going through the agent loop.
#[tauri::command]
pub async fn cmd_search_papers(
    state: State<'_, AppState>,
    review_id: String,
    query: String,
    source_names: Option<Vec<String>>,
    max_per_source: Option<usize>,
) -> CmdResult<serde_json::Value> {
    let max = max_per_source.unwrap_or(200).min(2000);
    let creds = sources::credentials::SourceCredentials::load(&state.db)
        .await
        .map_err(err)?;

    let all = sources::build_sources(&creds);

    let active: Vec<Box<dyn sources::PaperSource>> = if let Some(filter) = &source_names {
        all.into_iter()
            .filter(|s| filter.contains(&s.name().to_string()))
            .collect()
    } else {
        all
    };

    let active_refs: Vec<&dyn sources::PaperSource> = active.iter().map(|s| s.as_ref()).collect();

    let queries_vec = vec![query];
    let outcome = sources::search::search_and_save(
        &state.db,
        &review_id,
        &queries_vec,
        &active_refs,
        max,
    )
    .await
    .map_err(err)?;

    Ok(serde_json::json!({
        "fetched_unique": outcome.fetched_unique,
        "new_records": outcome.new_records,
        "merged_records": outcome.merged_records,
        "total_in_review": outcome.total_in_review,
        "errors": outcome.errors,
    }))
}

#[tauri::command]
pub async fn cmd_list_providers(state: State<'_, AppState>) -> CmdResult<Vec<ProviderInfo>> {
    ProviderRegistry::new(state.db.clone()).list().await.map_err(err)
}

#[tauri::command]
pub async fn cmd_set_provider(
    state: State<'_, AppState>,
    tier: String,
    name: String,
    model: String,
    base_url: Option<String>,
    api_key: Option<String>,
) -> CmdResult<()> {
    queries::set_setting(&state.db, &format!("provider.{tier}.name"), &name)
        .await
        .map_err(err)?;
    queries::set_setting(&state.db, &format!("provider.{tier}.model"), &model)
        .await
        .map_err(err)?;
    if let Some(url) = base_url {
        queries::set_setting(&state.db, &format!("provider.{tier}.base_url"), &url)
            .await
            .map_err(err)?;
    }
    if let Some(key) = api_key {
        queries::set_setting(&state.db, &format!("provider.{tier}.api_key"), &key)
            .await
            .map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn cmd_test_provider(state: State<'_, AppState>, tier: String) -> CmdResult<String> {
    let provider = ProviderRegistry::new(state.db.clone())
        .for_tier(&tier)
        .await
        .map_err(err)?;

    let messages = vec![ChatMessage {
        role: Role::User,
        content: MessageContent::Text("Reply with just the word OK.".to_string()),
    }];

    let mut stream = provider.stream_with_tools(messages, vec![]).await.map_err(err)?;
    let mut output = String::new();
    while let Some(item) = stream.next().await {
        match item.map_err(err)? {
            Delta::Text(t) => output.push_str(&t),
            Delta::Done => break,
            _ => {}
        }
    }
    Ok(output)
}

#[tauri::command]
pub async fn cmd_list_models(
    provider: String,
    base_url: Option<String>,
    api_key: Option<String>,
    embed_only: Option<bool>,
) -> CmdResult<Vec<String>> {
    crate::llm::models::list_models(
        &provider,
        base_url.as_deref(),
        api_key.as_deref(),
        embed_only.unwrap_or(false),
    )
    .await
    .map_err(err)
}

#[tauri::command]
pub async fn cmd_get_literature_api_status(
    state: State<'_, AppState>,
) -> CmdResult<LiteratureApiStatus> {
    sources::credentials::SourceCredentials::status(&state.db)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn cmd_set_literature_api_keys(
    state: State<'_, AppState>,
    openalex_api_key: Option<String>,
    semantic_scholar_api_key: Option<String>,
    ieee_api_key: Option<String>,
    brave_api_key: Option<String>,
    serper_key: Option<String>,
    tavily_key: Option<String>,
) -> CmdResult<()> {
    sources::credentials::SourceCredentials::save_keys(
        &state.db,
        openalex_api_key.as_deref(),
        semantic_scholar_api_key.as_deref(),
        ieee_api_key.as_deref(),
        brave_api_key.as_deref(),
        serper_key.as_deref(),
        tavily_key.as_deref(),
    )
    .await
    .map_err(err)
}

#[tauri::command]
pub async fn rename_session(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> CmdResult<Review> {
    queries::rename_review_name(&state.db, &id, &name)
        .await
        .map_err(err)?;
    let review = queries::get_review(&state.db, &id)
        .await
        .map_err(err)?
        .ok_or_else(|| "review not found".to_string())?;
    queries::sync_project_context(&state.db, &review.project_dir)
        .await
        .ok();
    Ok(review)
}

#[tauri::command]
pub async fn list_pipeline_logs(
    state: State<'_, AppState>,
    review_id: String,
) -> CmdResult<Vec<String>> {
    let review = queries::get_review(&state.db, &review_id)
        .await
        .map_err(err)?
        .ok_or_else(|| "review not found".to_string())?;
    crate::pipeline::log::list_log_files(Path::new(&review.project_dir), &review_id)
        .map_err(err)
}

#[tauri::command]
pub async fn read_pipeline_log(
    path: String,
    max_lines: Option<usize>,
) -> CmdResult<Vec<crate::pipeline::log::LogLine>> {
    crate::pipeline::log::tail_log_file(&path, max_lines.unwrap_or(100)).map_err(err)
}

#[tauri::command]
pub async fn list_project_files(project_dir: String) -> CmdResult<Vec<crate::pipeline::log::ProjectFileEntry>> {
    crate::pipeline::log::list_scaffold_files(Path::new(&project_dir)).map_err(err)
}

#[tauri::command]
pub async fn open_project_file(app: tauri::AppHandle, path: String) -> CmdResult<()> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    use tauri_plugin_opener::OpenerExt;

    let p = Path::new(&path);
    if !p.exists() {
        return Err("file not found".into());
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "pdf" {
        app.opener()
            .open_path(p.to_string_lossy().into_owned(), None::<&str>)
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    let title = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Archivist")
        .to_string();
    let body = if ext == "md" || ext == "markdown" || ext == "txt" || ext == "jsonl" {
        std::fs::read_to_string(p).map_err(|e| e.to_string())?
    } else {
        return Err(format!("unsupported file type: {ext}"));
    };

    let escaped: String = body
        .chars()
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            _ => c.to_string(),
        })
        .collect();
    let html = format!(
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>{title}</title>
<style>body{{font-family:ui-monospace,monospace;margin:1rem;white-space:pre-wrap;word-break:break-word;background:#fafafa;color:#111}}</style>
</head><body>{escaped}</body></html>"#
    );
    let encoded = urlencoding::encode(&html);
    let data_url = format!("data:text/html;charset=utf-8,{encoded}");
    let label = format!("viewer-{}", uuid::Uuid::new_v4());
    let url: tauri::Url = data_url
        .parse()
        .map_err(|_| "invalid viewer URL".to_string())?;
    WebviewWindowBuilder::new(&app, &label, WebviewUrl::External(url))
        .title(title)
        .inner_size(800.0, 600.0)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn list_pair_review(
    state: State<'_, AppState>,
    review_id: String,
    phase: String,
) -> CmdResult<Vec<queries::PairReviewItem>> {
    queries::list_pair_review_items(&state.db, &review_id, &phase)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn count_pair_review_pending(
    state: State<'_, AppState>,
    review_id: String,
) -> CmdResult<usize> {
    queries::count_pair_review_pending(&state.db, &review_id)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn set_human_screening_decision(
    state: State<'_, AppState>,
    paper_id: String,
    phase: String,
    decision: String,
    rationale: Option<String>,
) -> CmdResult<crate::storage::models::Paper> {
    queries::apply_human_screening_decision(
        &state.db,
        &paper_id,
        &phase,
        &decision,
        rationale.as_deref(),
    )
    .await
    .map_err(err)
}

#[tauri::command]
pub async fn open_pair_review_window(
    app: tauri::AppHandle,
    review_id: String,
    phase: Option<String>,
) -> CmdResult<()> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    let phase_q = phase.unwrap_or_else(|| "title".to_string());
    let label = format!("pair-review-{review_id}");
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.set_focus();
        return Ok(());
    }

    let path = format!("/pair-review/{review_id}?phase={phase_q}");
    let url = if cfg!(debug_assertions) {
        let parsed: tauri::Url = format!("http://localhost:1420{path}")
            .parse()
            .map_err(|_| "invalid pair review URL".to_string())?;
        WebviewUrl::External(parsed)
    } else {
        WebviewUrl::App(path.into())
    };

    WebviewWindowBuilder::new(&app, &label, url)
        .title("Archivist — Pair review")
        .inner_size(960.0, 720.0)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}
