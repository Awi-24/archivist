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
    let title_passed = count_state(papers, "title_passed");
    let abstract_passed = count_state(papers, "abstract_passed");
    let included = count_state(papers, "included");
    let title_screened = title_passed + abstract_passed + included + count_excl_phase(papers, "title");
    let abstract_screened =
        abstract_passed + included + count_excl_phase(papers, "abstract") + count_excl_phase(papers, "fulltext");
    let full_text_reviewed = included + count_excl_phase(papers, "fulltext");

    serde_json::json!({
        "type": "prisma_funnel",
        "identified": total,
        "title_screened": title_screened,
        "abstract_screened": abstract_screened,
        "full_text_reviewed": full_text_reviewed,
        "included": included,
    })
}

/// Sample of identified papers for Generative UI (`paper_batch` block).
pub fn paper_batch_block(papers: &[Paper], label: &str) -> serde_json::Value {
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
        "total": papers.len(),
        "label": label,
    })
}
