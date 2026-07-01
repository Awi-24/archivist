use tauri::ipc::Channel;

use crate::agent::AgentEvent;
use crate::pipeline::log::PipelineLogger;
use crate::state::AppState;
use crate::storage::queries;

use super::{auto_checkpoint, send_progress};

pub struct Rules {
    pub min_year: Option<i64>,
    pub max_year: Option<i64>,
    pub require_abstract: bool,
}

pub async fn run(
    state: &AppState,
    review_id: &str,
    rules: &Rules,
    channel: Option<&Channel<AgentEvent>>,
    tool_call_id: &str,
) -> anyhow::Result<(usize, usize)> {
    let review = queries::get_review(&state.db, review_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("review not found"))?;
    let logger = PipelineLogger::open(
        std::path::Path::new(&review.project_dir),
        review_id,
        "filter_deterministic",
    )?;
    logger.info(
        channel,
        &format!(
            "min_year={:?} max_year={:?} require_abstract={}",
            rules.min_year, rules.max_year, rules.require_abstract
        ),
        None,
    );

    let papers =
        queries::get_papers_by_state(&state.db, review_id, Some("identified")).await?;
    let total = papers.len();

    send_progress(
        channel,
        tool_call_id,
        &format!("Applying deterministic filters to {total} papers…"),
    );

    let mut passed = 0usize;
    let mut excluded = 0usize;

    for paper in &papers {
        let mut reason: Option<String> = None;

        // Year filter
        if let Some(min) = rules.min_year {
            if paper.year.map(|y| y < min).unwrap_or(false) {
                reason = Some(format!("Published before {min}"));
            }
        }
        if reason.is_none() {
            if let Some(max) = rules.max_year {
                if paper.year.map(|y| y > max).unwrap_or(false) {
                    reason = Some(format!("Published after {max}"));
                }
            }
        }

        // Abstract required
        if reason.is_none()
            && rules.require_abstract
            && paper.abstract_text.as_deref().map(str::is_empty).unwrap_or(true)
        {
            reason = Some("No abstract available".to_string());
        }

        if let Some(r) = reason {
            queries::update_paper_state(
                &state.db,
                &paper.id,
                "excluded",
                Some("deterministic"),
                Some(&r),
            )
            .await?;
            queries::insert_screening_event(
                &state.db,
                &paper.id,
                "deterministic",
                "exclude",
                None,
                Some(&r),
            )
            .await?;
            excluded += 1;
        } else {
            queries::update_paper_state(
                &state.db,
                &paper.id,
                "det_passed",
                None,
                None,
            )
            .await?;
            queries::insert_screening_event(
                &state.db,
                &paper.id,
                "deterministic",
                "include",
                None,
                Some("Passed all deterministic filters"),
            )
            .await?;
            passed += 1;
        }
    }

    send_progress(
        channel,
        tool_call_id,
        &format!("Done: {passed} passed, {excluded} excluded"),
    );

    auto_checkpoint(
        &state.db,
        review_id,
        "after_deterministic_filter",
        channel,
        tool_call_id,
    )
    .await?;

    logger.completed(channel, &format!("{passed} passed, {excluded} excluded"));

    Ok((passed, excluded))
}
