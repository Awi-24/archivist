use serde::Deserialize;
use tauri::ipc::Channel;

use crate::agent::AgentEvent;
use crate::llm::LlmProvider;
use crate::pipeline::log::PipelineLogger;
use crate::state::AppState;
use crate::storage::queries;

use super::{auto_checkpoint, complete, extract_json, send_progress, Decision};

pub async fn run(
    state: &AppState,
    review_id: &str,
    provider: &dyn LlmProvider,
    inclusion_criteria: &str,
    channel: Option<&Channel<AgentEvent>>,
    tool_call_id: &str,
) -> anyhow::Result<(usize, usize)> {
    let papers =
        queries::get_papers_by_state(&state.db, review_id, Some("title_passed")).await?;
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
        "screen_abstracts",
    )?;
    logger.info(channel, &format!("screening {total} papers"), None);

    let research_q = review
        .research_q
        .clone()
        .unwrap_or_else(|| "not specified".to_string());

    let model_id = provider.model_id().to_string();
    let mut passed = 0usize;
    let mut excluded = 0usize;

    for (i, paper) in papers.iter().enumerate() {
        send_progress(
            channel,
            tool_call_id,
            &format!("Screening abstracts: {}/{total}…", i + 1),
        );

        // Papers without abstract → exclude
        let abstract_text = match paper.abstract_text.as_deref().filter(|a| !a.is_empty()) {
            Some(a) => a.to_string(),
            None => {
                queries::update_paper_state(
                    &state.db,
                    &paper.id,
                    "excluded",
                    Some("abstract"),
                    Some("No abstract available"),
                )
                .await?;
                queries::insert_screening_event(
                    &state.db,
                    &paper.id,
                    "abstract",
                    "exclude",
                    Some(&model_id),
                    Some("No abstract available"),
                )
                .await?;
                excluded += 1;
                continue;
            }
        };

        let dec = screen_one(
            provider,
            &research_q,
            inclusion_criteria,
            &paper.title,
            &abstract_text,
        )
        .await?;

        let new_state =
            if dec.decision == Decision::Include { "abstract_passed" } else { "excluded" };
        queries::update_paper_state(
            &state.db,
            &paper.id,
            new_state,
            if dec.decision == Decision::Exclude { Some("abstract") } else { None },
            if dec.decision == Decision::Exclude { Some(dec.reason.as_str()) } else { None },
        )
        .await?;
        queries::insert_screening_event(
            &state.db,
            &paper.id,
            "abstract",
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

    send_progress(
        channel,
        tool_call_id,
        &format!("Abstract screening done: {passed} passed, {excluded} excluded"),
    );

    auto_checkpoint(
        &state.db,
        review_id,
        "after_abstract_screening",
        channel,
        tool_call_id,
    )
    .await?;

    logger.completed(channel, &format!("{passed} passed, {excluded} excluded"));
    Ok((passed, excluded))
}

// ── Single-paper LLM call ─────────────────────────────────────────────────────

#[derive(Deserialize)]
struct RawDecision {
    decision: String,
    reason: String,
}

async fn screen_one(
    provider: &dyn LlmProvider,
    research_q: &str,
    inclusion_criteria: &str,
    title: &str,
    abstract_text: &str,
) -> anyhow::Result<super::ScreenDecision> {
    let system = format!(
        "You are a systematic review screener.\n\
         Research question: {research_q}\n\
         Inclusion criteria: {inclusion_criteria}\n\n\
         Decide INCLUDE or EXCLUDE for the paper below based on its title and abstract.\n\
         Respond with ONLY JSON (no extra text):\n\
         {{\"decision\":\"include\"|\"exclude\",\"reason\":\"<one sentence>\"}}"
    );

    let user = format!(
        "Title: \"{title}\"\nAbstract: \"{abstract_text}\"",
        title = title.replace('"', "'"),
        abstract_text = abstract_text.chars().take(2000).collect::<String>().replace('"', "'")
    );

    let raw = complete(provider, &system, &user).await?;
    let json_str = extract_json(&raw);

    let parsed: RawDecision = serde_json::from_str(json_str).unwrap_or(RawDecision {
        decision: "include".into(),
        reason: "Could not parse LLM response; defaulting to include".into(),
    });

    Ok(super::ScreenDecision {
        paper_id: String::new(), // caller sets paper_id
        decision: Decision::from_str(&parsed.decision),
        reason: parsed.reason,
    })
}
