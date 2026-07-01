//! Unified literature search: multi-query, cross-source dedup, merge into review DB.

use crate::storage::{queries, DbPool};

use super::{dedupe, PaperRecord, PaperSource};

#[derive(Debug, Clone, serde::Serialize)]
pub struct SearchOutcome {
    /// Unique records fetched across all queries/sources (after in-memory dedup).
    pub fetched_unique: usize,
    /// New paper rows inserted into the review.
    pub new_records: usize,
    /// Existing rows updated/merged (same DOI or title).
    pub merged_records: usize,
    /// Total papers now in the review.
    pub total_in_review: usize,
    pub errors: Vec<String>,
}

/// Run one or more queries across sources, dedupe, and merge into the review database.
pub async fn search_and_save(
    pool: &DbPool,
    review_id: &str,
    query_strings: &[String],
    sources: &[&dyn PaperSource],
    max_per_source: usize,
) -> anyhow::Result<SearchOutcome> {
    let before_total = queries::get_papers_by_state(pool, review_id, None)
        .await?
        .len();

    let mut all_records: Vec<PaperRecord> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for query in query_strings {
        if query.trim().is_empty() {
            continue;
        }
        for src in sources {
            match src.search(query, max_per_source).await {
                Ok(records) if !records.is_empty() => {
                    all_records.extend(records);
                    all_records = dedupe(all_records);
                }
                Ok(_) => {}
                Err(e) => errors.push(format!("{} [{query}]: {e}", src.name())),
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    }

    all_records = dedupe(all_records);
    let fetched_unique = all_records.len();

    let mut new_records = 0usize;
    let mut merged_records = 0usize;

    for rec in &all_records {
        let np = rec.to_new_paper(review_id);
        match queries::upsert_paper_merged(pool, &np).await {
            Ok((_, queries::UpsertMerge::Inserted)) => new_records += 1,
            Ok((_, queries::UpsertMerge::UpdatedSameSource)) => merged_records += 1,
            Ok((_, queries::UpsertMerge::MergedDuplicate)) => merged_records += 1,
            Err(e) => errors.push(format!("upsert: {e}")),
        }
    }

    let total_in_review = queries::get_papers_by_state(pool, review_id, None)
        .await?
        .len();

    // If nothing new but we had papers before, merged counts reflect metadata refresh
    let _ = before_total;

    Ok(SearchOutcome {
        fetched_unique,
        new_records,
        merged_records,
        total_in_review,
        errors,
    })
}
