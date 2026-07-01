use tauri::ipc::Channel;

use crate::agent::AgentEvent;
use crate::llm::LlmProvider;
use crate::rag::{
    embed::EmbedClient,
    retrieval::{self, RetrievalConfig},
};
use crate::state::AppState;
use crate::storage::queries;

use super::{auto_checkpoint, complete, extract_json, send_progress, Decision};

#[allow(clippy::too_many_arguments)]
pub async fn run(
    state: &AppState,
    review_id: &str,
    provider: &dyn LlmProvider,
    embed_client: &EmbedClient,
    inclusion_criteria: &str,
    retrieval_config: &RetrievalConfig,
    channel: Option<&Channel<AgentEvent>>,
    tool_call_id: &str,
) -> anyhow::Result<(usize, usize, usize)> {
    let model_id = provider.model_id().to_string();
    let research_q = queries::get_review(&state.db, review_id)
        .await?
        .and_then(|r| r.research_q)
        .unwrap_or_else(|| "not specified".to_string());

    let papers = queries::get_papers_by_state(&state.db, review_id, Some("abstract_passed")).await?;
    let search_queries = retrieval::screening_queries(&research_q, inclusion_criteria);

    let total = papers.len();
    let mut passed = 0usize;
    let mut excluded = 0usize;
    let mut no_pdf = 0usize;

    for (i, paper) in papers.iter().enumerate() {
        send_progress(
            channel,
            tool_call_id,
            &format!("Full-text screening: {}/{total}…", i + 1),
        );

        if !queries::has_chunks(&state.db, &paper.id).await? {
            no_pdf += 1;
            continue;
        }

        let context = retrieval::retrieve_context(
            &state.db,
            &paper.id,
            embed_client,
            &search_queries,
            retrieval_config,
        )
        .await?;

        if context.is_empty() {
            no_pdf += 1;
            continue;
        }

        let system = format!(
            "You are a systematic review screener doing full-text assessment.\n\
Research question: {research_q}\n\
Inclusion criteria: {inclusion_criteria}\n\n\
Below are the most relevant sections from the paper's full text \
(retrieved via semantic search with parent-context expansion).\n\
Decide INCLUDE or EXCLUDE based on this evidence.\n\
If the sections are insufficient to decide, respond with exclude and \
reason \"insufficient evidence in retrieved sections\".\n\
Respond with ONLY JSON: {{\"decision\":\"include\"|\"exclude\",\"reason\":\"<one sentence>\"}}"
        );
        let user = format!(
            "Title: \"{}\"\n\nRelevant sections:\n{}",
            paper.title.replace('"', "'"),
            context
        );

        let raw = complete(provider, &system, &user).await?;
        let json_str = extract_json(&raw);

        #[derive(serde::Deserialize)]
        struct RawDec {
            decision: String,
            reason: String,
        }
        let dec: RawDec = serde_json::from_str(json_str).unwrap_or(RawDec {
            decision: "include".into(),
            reason: "Could not parse LLM response; defaulting to include".into(),
        });

        let is_include = Decision::from_str(&dec.decision) == Decision::Include;
        let new_state = if is_include { "included" } else { "excluded" };

        queries::update_paper_state(
            &state.db,
            &paper.id,
            new_state,
            if !is_include { Some("fulltext") } else { None },
            if !is_include { Some(dec.reason.as_str()) } else { None },
        )
        .await?;
        queries::insert_screening_event(
            &state.db,
            &paper.id,
            "fulltext",
            if is_include { "include" } else { "exclude" },
            Some(&model_id),
            Some(&dec.reason),
        )
        .await?;

        if is_include {
            passed += 1;
        } else {
            excluded += 1;
        }
    }

    send_progress(
        channel,
        tool_call_id,
        &format!("Full-text done: {passed} included, {excluded} excluded, {no_pdf} skipped (no PDF)"),
    );

    auto_checkpoint(
        &state.db,
        review_id,
        "after_fulltext_screening",
        channel,
        tool_call_id,
    )
    .await?;

    Ok((passed, excluded, no_pdf))
}
