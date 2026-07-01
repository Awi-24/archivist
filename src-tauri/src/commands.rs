use futures::StreamExt;
use tauri::{ipc::Channel, State};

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
pub async fn ensure_project_scaffold(project_dir: String) -> CmdResult<String> {
    let root = project::ensure_scaffold(Path::new(&project_dir)).map_err(err)?;
    Ok(root.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn create_session(
    state: State<'_, AppState>,
    name: String,
    project_dir: String,
) -> CmdResult<Review> {
    project::ensure_scaffold(Path::new(&project_dir)).map_err(err)?;
    queries::create_review(&state.db, &name, &project_dir)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn list_sessions(state: State<'_, AppState>) -> CmdResult<Vec<Review>> {
    queries::list_reviews(&state.db).await.map_err(err)
}

#[tauri::command]
pub async fn get_session(state: State<'_, AppState>, id: String) -> CmdResult<Option<Review>> {
    let review = queries::get_review(&state.db, &id).await.map_err(err)?;
    if let Some(ref r) = review {
        project::ensure_scaffold(Path::new(&r.project_dir)).map_err(err)?;
    }
    Ok(review)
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

    let mut records: Vec<sources::PaperRecord> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for src in &active {
        match src.search(&query, max).await {
            Ok(r) => records.extend(r),
            Err(e) => errors.push(format!("{}: {e}", src.name())),
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    let deduped = sources::dedupe(records);
    let total = deduped.len();

    for rec in &deduped {
        if let Err(e) = queries::upsert_paper(&state.db, &rec.to_new_paper(&review_id)).await {
            errors.push(format!("upsert: {e}"));
        }
    }

    Ok(serde_json::json!({
        "saved": total,
        "errors": errors,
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
