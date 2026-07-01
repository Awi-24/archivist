use std::collections::HashSet;

use serde::Deserialize;
use tauri::ipc::Channel;

use crate::agent::AgentEvent;
use crate::llm::LlmProvider;
use crate::pipeline::log::PipelineLogger;
use crate::state::AppState;
use crate::storage::{models::Paper, queries};

use super::{auto_checkpoint, complete, extract_json, send_progress, Decision};

pub async fn run(
    state: &AppState,
    review_id: &str,
    provider: &dyn LlmProvider,
    inclusion_criteria: &str,
    batch_size: usize,
    channel: Option<&Channel<AgentEvent>>,
    tool_call_id: &str,
) -> anyhow::Result<(usize, usize)> {
    let papers =
        queries::get_papers_by_state(&state.db, review_id, Some("det_passed")).await?;
    let total = papers.len();

    if total == 0 {
        return Ok((0, 0));
    }

    let review = queries::get_review(&state.db, review_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("review not found"))?;
    let logger = PipelineLogger::open(
        std::path::Path::new(&review.project_dir),
        review_id,
        "screen_titles",
    )?;
    logger.info(channel, &format!("screening {total} papers"), None);

    let research_q = review
        .research_q
        .clone()
        .unwrap_or_else(|| "not specified".to_string());

    let model_id = provider.model_id().to_string();
    let batch = batch_size.max(1);
    let mut passed = 0usize;
    let mut excluded = 0usize;
    let mut done = 0usize;

    for chunk in papers.chunks(batch) {
        send_progress(
            channel,
            tool_call_id,
            &format!("Screening titles: {done}/{total}…"),
        );

        let decisions = screen_batch(provider, &research_q, inclusion_criteria, chunk).await?;
        let valid_ids: HashSet<&str> = chunk.iter().map(|p| p.id.as_str()).collect();

        for dec in decisions {
            if !valid_ids.contains(dec.paper_id.as_str()) {
                logger.warn(
                    channel,
                    &format!("ignored invalid paper id from LLM: {}", dec.paper_id),
                    Some(&dec.paper_id),
                );
                continue;
            }
            let new_state = if dec.decision == Decision::Include {
                "title_passed"
            } else {
                "excluded"
            };
            queries::update_paper_state(
                &state.db,
                &dec.paper_id,
                new_state,
                if dec.decision == Decision::Exclude { Some("title") } else { None },
                if dec.decision == Decision::Exclude { Some(dec.reason.as_str()) } else { None },
            )
            .await?;
            queries::insert_screening_event(
                &state.db,
                &dec.paper_id,
                "title",
                if dec.decision == Decision::Include { "include" } else { "exclude" },
                Some(&model_id),
                Some(&dec.reason),
            )
            .await?;
            if dec.decision == Decision::Include {
                passed += 1;
            } else {
                excluded += 1;
            }
        }

        done += chunk.len();
    }

    send_progress(
        channel,
        tool_call_id,
        &format!("Title screening done: {passed} passed, {excluded} excluded"),
    );

    auto_checkpoint(
        &state.db,
        review_id,
        "after_title_screening",
        channel,
        tool_call_id,
    )
    .await?;

    logger.completed(channel, &format!("{passed} passed, {excluded} excluded"));
    Ok((passed, excluded))
}

// ── Batch LLM call ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct RawDecision {
    id: String,
    decision: String,
    reason: String,
}

async fn screen_batch(
    provider: &dyn LlmProvider,
    research_q: &str,
    inclusion_criteria: &str,
    papers: &[Paper],
) -> anyhow::Result<Vec<super::ScreenDecision>> {
    let system = format!(
        "You are a systematic review screener.\n\
         Research question: {research_q}\n\
         Inclusion criteria: {inclusion_criteria}\n\n\
         For each paper, decide INCLUDE or EXCLUDE based solely on the title.\n\
         Respond with ONLY a JSON array, no extra text:\n\
         [{{\"id\":\"<paper_id>\",\"decision\":\"include\"|\"exclude\",\"reason\":\"<one sentence>\"}}]"
    );

    let paper_list: String = papers
        .iter()
        .map(|p| format!("- id:{} title:\"{}\"", p.id, p.title.replace('"', "'")))
        .collect::<Vec<_>>()
        .join("\n");

    let raw = complete(provider, &system, &paper_list).await?;
    let json_str = extract_json(&raw);

    let parsed: Vec<RawDecision> = serde_json::from_str(json_str).unwrap_or_else(|_| {
        // Lenient fallback: include everything on parse error
        papers
            .iter()
            .map(|p| RawDecision {
                id: p.id.clone(),
                decision: "include".into(),
                reason: "Could not parse LLM response; defaulting to include".into(),
            })
            .collect()
    });

    let decisions = parsed
        .into_iter()
        .map(|d| super::ScreenDecision {
            paper_id: d.id,
            decision: Decision::from_str(&d.decision),
            reason: d.reason,
        })
        .collect();

    Ok(decisions)
}
