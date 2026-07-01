use crate::storage::models::Paper;

fn count_state(papers: &[Paper], state: &str) -> usize {
    papers.iter().filter(|p| p.screening_state == state).count()
}

fn count_excl_phase(papers: &[Paper], phase: &str) -> usize {
    papers
        .iter()
        .filter(|p| p.exclusion_phase.as_deref() == Some(phase))
        .count()
}

/// PRISMA funnel card for Generative UI (`prisma_funnel` block).
pub fn prisma_funnel_block(papers: &[Paper]) -> serde_json::Value {
    let total = papers.len();
    let identified = count_state(papers, "identified");
    let det_passed = count_state(papers, "det_passed");
    let title_passed = count_state(papers, "title_passed");
    let abstract_passed = count_state(papers, "abstract_passed");
    let included = count_state(papers, "included");
    let excluded = count_state(papers, "excluded");
    let title_screened = title_passed
        + abstract_passed
        + included
        + count_excl_phase(papers, "title");
    let abstract_screened =
        abstract_passed + included + count_excl_phase(papers, "abstract") + count_excl_phase(papers, "fulltext");
    let full_text_reviewed = included + count_excl_phase(papers, "fulltext");

    serde_json::json!({
        "type": "prisma_funnel",
        "identified": total,
        "awaiting_filter": identified,
        "after_det_filter": det_passed,
        "excluded": excluded,
        "title_screened": title_screened,
        "abstract_screened": abstract_screened,
        "full_text_reviewed": full_text_reviewed,
        "included": included,
    })
}

/// Plain-text PRISMA counts for `get_stats` (no duplicate funnel card — screening tools render the chart).
pub fn prisma_stats_summary(papers: &[Paper]) -> String {
    let f = prisma_funnel_block(papers);
    format!(
        "PRISMA counts — records: {}, awaiting filter: {}, after filters: {}, title screened: {}, abstract screened: {}, full text reviewed: {}, included: {}, excluded: {}",
        f["identified"].as_u64().unwrap_or(0),
        f["awaiting_filter"].as_u64().unwrap_or(0),
        f["after_det_filter"].as_u64().unwrap_or(0),
        f["title_screened"].as_u64().unwrap_or(0),
        f["abstract_screened"].as_u64().unwrap_or(0),
        f["full_text_reviewed"].as_u64().unwrap_or(0),
        f["included"].as_u64().unwrap_or(0),
        f["excluded"].as_u64().unwrap_or(0),
    )
}

/// Sample of identified papers for Generative UI (`paper_batch` block).
pub fn paper_batch_block(
    papers: &[Paper],
    label: &str,
    new_count: usize,
    total_in_review: usize,
) -> serde_json::Value {
    let sample: Vec<serde_json::Value> = papers
        .iter()
        .take(8)
        .map(|p| {
            serde_json::json!({
                "paper_id": p.id,
                "title": p.title,
            })
        })
        .collect();

    serde_json::json!({
        "type": "paper_batch",
        "papers": sample,
        "total": total_in_review,
        "new_count": new_count,
        "label": label,
    })
}
