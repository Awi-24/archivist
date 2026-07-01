use super::{models::*, DbPool};


fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

// ── Reviews ──────────────────────────────────────────────────────────────────

pub async fn create_review(
    pool: &DbPool,
    name: &str,
    project_dir: &str,
    parent_review_id: Option<&str>,
    focus_note: Option<&str>,
) -> anyhow::Result<Review> {
    let project_dir = crate::project::resolve_project_dir(project_dir)?
        .to_string_lossy()
        .into_owned();
    let (research_q, protocol) = if let Some(pid) = parent_review_id {
        match get_review(pool, pid).await? {
            Some(parent) if crate::project::project_dirs_equal(&parent.project_dir, &project_dir) => {
                (parent.research_q, parent.protocol)
            }
            _ => (None, None),
        }
    } else {
        (None, None)
    };

    let id = new_id();
    let ts = now();
    sqlx::query(
        "INSERT INTO reviews (id, name, project_dir, phase, parent_review_id, focus_note, research_q, protocol, created_at, updated_at) \
         VALUES (?, ?, ?, 'setup', ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(name)
    .bind(project_dir)
    .bind(parent_review_id)
    .bind(focus_note)
    .bind(&research_q)
    .bind(&protocol)
    .bind(&ts)
    .bind(&ts)
    .execute(pool)
    .await?;
    get_review(pool, &id).await?.ok_or_else(|| anyhow::anyhow!("review not found after insert"))
}

pub async fn get_review(pool: &DbPool, id: &str) -> anyhow::Result<Option<Review>> {
    let row = sqlx::query_as::<_, Review>("SELECT * FROM reviews WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

pub async fn list_reviews(pool: &DbPool) -> anyhow::Result<Vec<Review>> {
    let rows = sqlx::query_as::<_, Review>("SELECT * FROM reviews ORDER BY created_at DESC")
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

pub async fn list_reviews_for_project(pool: &DbPool, project_dir: &str) -> anyhow::Result<Vec<Review>> {
    let norm = crate::project::resolve_project_dir(project_dir)?;
    let norm_str = norm.to_string_lossy().into_owned();
    let project_path = std::path::Path::new(&norm_str);
    let registered = crate::project::list_registered_review_ids(project_path);

    let rows = list_reviews(pool).await?;
    let mut out = Vec::new();
    for r in rows {
        if !crate::project::project_dirs_equal(&r.project_dir, &norm_str) {
            continue;
        }
        match &registered {
            Some(ids) if !ids.contains(&r.id) => continue,
            _ => {}
        }
        let repaired = repair_review_project_dir(pool, &r).await?;
        out.push(repaired);
    }
    out.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Ok(out)
}

/// Fix reviews saved with `.../.archivist` as project_dir instead of the parent folder.
pub async fn repair_review_project_dir(pool: &DbPool, review: &Review) -> anyhow::Result<Review> {
    let resolved = crate::project::resolve_project_dir(&review.project_dir)?;
    let resolved_str = resolved.to_string_lossy().into_owned();
    if crate::project::paths_equal(&review.project_dir, &resolved_str) {
        return Ok(review.clone());
    }
    sqlx::query("UPDATE reviews SET project_dir = ? WHERE id = ?")
        .bind(&resolved_str)
        .bind(&review.id)
        .execute(pool)
        .await?;
    get_review(pool, &review.id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("review not found after project_dir repair"))
}

pub async fn delete_review(pool: &DbPool, id: &str) -> anyhow::Result<Option<String>> {
    let review = get_review(pool, id).await?;
    sqlx::query("DELETE FROM reviews WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(review.map(|r| r.project_dir))
}

/// Delete every review (and cascaded data) for a project folder.
pub async fn delete_reviews_for_project(pool: &DbPool, project_dir: &str) -> anyhow::Result<usize> {
    let reviews = list_reviews_for_project(pool, project_dir).await?;
    let count = reviews.len();
    for r in reviews {
        sqlx::query("DELETE FROM reviews WHERE id = ?")
            .bind(&r.id)
            .execute(pool)
            .await?;
    }
    Ok(count)
}

#[allow(dead_code)]
pub async fn update_review_phase(pool: &DbPool, id: &str, phase: &str) -> anyhow::Result<()> {
    sqlx::query("UPDATE reviews SET phase = ?, updated_at = ? WHERE id = ?")
        .bind(phase)
        .bind(now())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_review_fields(
    pool: &DbPool,
    id: &str,
    research_q: Option<&str>,
    protocol: Option<&str>,
) -> anyhow::Result<()> {
    sqlx::query("UPDATE reviews SET research_q = ?, protocol = ?, updated_at = ? WHERE id = ?")
        .bind(research_q)
        .bind(protocol)
        .bind(now())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn rename_review_name(pool: &DbPool, id: &str, name: &str) -> anyhow::Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        anyhow::bail!("name cannot be empty");
    }
    sqlx::query("UPDATE reviews SET name = ?, updated_at = ? WHERE id = ?")
        .bind(trimmed)
        .bind(now())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Persist `.archivist/project_context.json` for agent / human reference.
pub async fn sync_project_context(pool: &DbPool, project_dir: &str) -> anyhow::Result<()> {
    let reviews = list_reviews_for_project(pool, project_dir).await?;
    let mut entries = Vec::with_capacity(reviews.len());

    for r in &reviews {
        let papers = get_papers_by_state(pool, &r.id, None).await?;
        entries.push(serde_json::json!({
            "id": r.id,
            "name": r.name,
            "phase": r.phase,
            "parent_review_id": r.parent_review_id,
            "focus_note": r.focus_note,
            "research_q": r.research_q,
            "protocol_preview": r.protocol.as_deref().map(|p| truncate_chars(p, 400)),
            "funnel": {
                "total": papers.len(),
                "identified": papers.iter().filter(|p| p.screening_state == "identified").count(),
                "det_passed": papers.iter().filter(|p| p.screening_state == "det_passed").count(),
                "title_passed": papers.iter().filter(|p| p.screening_state == "title_passed").count(),
                "abstract_passed": papers.iter().filter(|p| p.screening_state == "abstract_passed").count(),
                "included": papers.iter().filter(|p| p.screening_state == "included").count(),
                "excluded": papers.iter().filter(|p| p.screening_state == "excluded").count(),
            },
            "updated_at": r.updated_at,
        }));
    }

    let doc = serde_json::json!({
        "version": 1,
        "project_dir": project_dir,
        "synced_at": now(),
        "reviews": entries,
    });

    crate::project::write_project_context(std::path::Path::new(project_dir), &doc)?;

    let path = std::path::Path::new(project_dir);
    let mut papers_by_review = Vec::new();
    let mut checkpoints_by_review = Vec::new();
    for r in &reviews {
        let papers = get_papers_by_state(pool, &r.id, None).await?;
        papers_by_review.push((r.id.clone(), papers));
        let cps = list_checkpoints(pool, &r.id).await?;
        checkpoints_by_review.push((r.id.clone(), cps));
    }
    crate::project::export::export_project_snapshot(
        path,
        &reviews,
        &papers_by_review,
        &checkpoints_by_review,
    )
    .ok();

    Ok(())
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    s.chars().take(max).collect::<String>() + "…"
}

// ── Messages ─────────────────────────────────────────────────────────────────

pub async fn insert_message(
    pool: &DbPool,
    review_id: &str,
    role: &str,
    turn_index: i64,
    blocks: &str,
) -> anyhow::Result<Message> {
    let id = new_id();
    let ts = now();
    sqlx::query(
        "INSERT INTO messages (id, review_id, role, turn_index, blocks, created_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(review_id)
    .bind(role)
    .bind(turn_index)
    .bind(blocks)
    .bind(&ts)
    .execute(pool)
    .await?;
    let row = sqlx::query_as::<_, Message>("SELECT * FROM messages WHERE id = ?")
        .bind(&id)
        .fetch_one(pool)
        .await?;
    Ok(row)
}

pub async fn list_messages(pool: &DbPool, review_id: &str) -> anyhow::Result<Vec<Message>> {
    let rows = sqlx::query_as::<_, Message>(
        "SELECT * FROM messages WHERE review_id = ? ORDER BY turn_index ASC",
    )
    .bind(review_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

// ── Papers ────────────────────────────────────────────────────────────────────

pub async fn upsert_paper(pool: &DbPool, p: &NewPaper) -> anyhow::Result<Paper> {
    let id = new_id();
    let ts = now();
    sqlx::query(
        "INSERT INTO papers \
           (id, review_id, source, source_id, title, authors, year, \"abstract\", doi, citations, oa_url, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(review_id, source, source_id) DO UPDATE SET \
           title      = excluded.title, \
           authors    = excluded.authors, \
           year       = excluded.year, \
           \"abstract\" = excluded.\"abstract\", \
           doi        = excluded.doi, \
           citations  = excluded.citations, \
           oa_url     = excluded.oa_url",
    )
    .bind(&id)
    .bind(&p.review_id)
    .bind(&p.source)
    .bind(&p.source_id)
    .bind(&p.title)
    .bind(&p.authors)
    .bind(p.year)
    .bind(&p.abstract_text)
    .bind(&p.doi)
    .bind(p.citations)
    .bind(&p.oa_url)
    .bind(&ts)
    .execute(pool)
    .await?;

    let row = sqlx::query_as::<_, Paper>(
        "SELECT * FROM papers WHERE review_id = ? AND source = ? AND source_id = ?",
    )
    .bind(&p.review_id)
    .bind(&p.source)
    .bind(&p.source_id)
    .fetch_one(pool)
    .await?;
    Ok(row)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpsertMerge {
    Inserted,
    UpdatedSameSource,
    MergedDuplicate,
}

pub async fn upsert_paper_merged(pool: &DbPool, p: &NewPaper) -> anyhow::Result<(Paper, UpsertMerge)> {
    let same_source: Option<Paper> = sqlx::query_as::<_, Paper>(
        "SELECT * FROM papers WHERE review_id = ? AND source = ? AND source_id = ?",
    )
    .bind(&p.review_id)
    .bind(&p.source)
    .bind(&p.source_id)
    .fetch_optional(pool)
    .await?;

    if same_source.is_some() {
        let paper = upsert_paper(pool, p).await?;
        return Ok((paper, UpsertMerge::UpdatedSameSource));
    }

    if let Some(dup) = find_duplicate_paper(pool, &p.review_id, p).await? {
        let paper = merge_paper_metadata(pool, &dup, p).await?;
        return Ok((paper, UpsertMerge::MergedDuplicate));
    }

    let paper = upsert_paper(pool, p).await?;
    Ok((paper, UpsertMerge::Inserted))
}

async fn find_duplicate_paper(
    pool: &DbPool,
    review_id: &str,
    incoming: &NewPaper,
) -> anyhow::Result<Option<Paper>> {
    let papers = get_papers_by_state(pool, review_id, None).await?;

    if let Some(doi) = incoming.doi.as_deref().filter(|s| !s.is_empty()) {
        let bare = crate::sources::normalize_doi(doi).to_lowercase();
        if let Some(found) = papers.iter().find(|paper| {
            paper
                .doi
                .as_deref()
                .map(|d| crate::sources::normalize_doi(d).to_lowercase())
                == Some(bare.clone())
        }) {
            return Ok(Some(found.clone()));
        }
    }

    let title_key = crate::sources::normalize_title_key(&incoming.title);
    if title_key.len() >= 8 {
        if let Some(found) = papers.iter().find(|paper| {
            crate::sources::normalize_title_key(&paper.title) == title_key
        }) {
            return Ok(Some(found.clone()));
        }
    }

    Ok(None)
}

async fn merge_paper_metadata(
    pool: &DbPool,
    existing: &Paper,
    incoming: &NewPaper,
) -> anyhow::Result<Paper> {
    let title = if incoming.title.len() > existing.title.len() {
        incoming.title.as_str()
    } else {
        existing.title.as_str()
    };
    let authors = if incoming.authors.len() > existing.authors.len() {
        incoming.authors.as_str()
    } else {
        existing.authors.as_str()
    };
    let abstract_text = incoming
        .abstract_text
        .as_ref()
        .filter(|a| !a.is_empty())
        .or(existing.abstract_text.as_ref());
    let doi = incoming
        .doi
        .as_ref()
        .filter(|d| !d.is_empty())
        .or(existing.doi.as_ref());
    let oa_url = incoming
        .oa_url
        .as_ref()
        .filter(|u| !u.is_empty())
        .or(existing.oa_url.as_ref());
    let year = incoming.year.or(existing.year);
    let citations = incoming.citations.or(existing.citations);

    sqlx::query(
        "UPDATE papers SET title = ?, authors = ?, year = ?, \"abstract\" = ?, doi = ?, citations = ?, oa_url = ? WHERE id = ?",
    )
    .bind(title)
    .bind(authors)
    .bind(year)
    .bind(abstract_text)
    .bind(doi)
    .bind(citations)
    .bind(oa_url)
    .bind(&existing.id)
    .execute(pool)
    .await?;

    get_paper_by_id(pool, &existing.id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("paper not found after merge"))
}

pub async fn get_papers_by_state(
    pool: &DbPool,
    review_id: &str,
    state: Option<&str>,
) -> anyhow::Result<Vec<Paper>> {
    let rows = match state {
        Some(s) => {
            sqlx::query_as::<_, Paper>(
                "SELECT * FROM papers WHERE review_id = ? AND screening_state = ? ORDER BY created_at ASC",
            )
            .bind(review_id)
            .bind(s)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query_as::<_, Paper>(
                "SELECT * FROM papers WHERE review_id = ? ORDER BY created_at ASC",
            )
            .bind(review_id)
            .fetch_all(pool)
            .await?
        }
    };
    Ok(rows)
}

pub async fn update_paper_state(
    pool: &DbPool,
    paper_id: &str,
    state: &str,
    exclusion_phase: Option<&str>,
    exclusion_reason: Option<&str>,
) -> anyhow::Result<()> {
    sqlx::query(
        "UPDATE papers SET screening_state = ?, exclusion_phase = ?, exclusion_reason = ? WHERE id = ?",
    )
    .bind(state)
    .bind(exclusion_phase)
    .bind(exclusion_reason)
    .bind(paper_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_paper_by_id(pool: &DbPool, paper_id: &str) -> anyhow::Result<Option<Paper>> {
    let row = sqlx::query_as::<_, Paper>("SELECT * FROM papers WHERE id = ?")
        .bind(paper_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

pub async fn list_screening_events_for_paper(
    pool: &DbPool,
    paper_id: &str,
    phase: &str,
) -> anyhow::Result<Vec<ScreeningEvent>> {
    let rows = sqlx::query_as::<_, ScreeningEvent>(
        "SELECT * FROM screening_events WHERE paper_id = ? AND phase = ? ORDER BY created_at ASC",
    )
    .bind(paper_id)
    .bind(phase)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[derive(Debug, serde::Serialize)]
pub struct PairReviewItem {
    pub paper: Paper,
    pub ai_decision: Option<String>,
    pub ai_rationale: Option<String>,
    pub ai_model: Option<String>,
    pub human_decision: Option<String>,
    pub human_rationale: Option<String>,
}

fn paper_in_pair_review_phase(paper: &Paper, phase: &str) -> bool {
    match phase {
        "title" => {
            paper.screening_state == "det_passed"
                || paper.screening_state == "title_passed"
                || (paper.screening_state == "excluded"
                    && paper.exclusion_phase.as_deref() == Some("title"))
        }
        "abstract" => {
            paper.screening_state == "title_passed"
                || paper.screening_state == "abstract_passed"
                || (paper.screening_state == "excluded"
                    && paper.exclusion_phase.as_deref() == Some("abstract"))
        }
        "fulltext" => {
            paper.screening_state == "abstract_passed"
                || paper.screening_state == "included"
                || (paper.screening_state == "excluded"
                    && paper.exclusion_phase.as_deref() == Some("fulltext"))
        }
        _ => false,
    }
}

pub async fn list_pair_review_items(
    pool: &DbPool,
    review_id: &str,
    phase: &str,
) -> anyhow::Result<Vec<PairReviewItem>> {
    let papers = get_papers_by_state(pool, review_id, None).await?;
    let mut out = Vec::new();
    for paper in papers {
        if !paper_in_pair_review_phase(&paper, phase) {
            continue;
        }
        let events = list_screening_events_for_paper(pool, &paper.id, phase).await?;
        let ai = events
            .iter()
            .filter(|e| e.model.as_deref() != Some("human"))
            .last();
        let human = events
            .iter()
            .filter(|e| e.model.as_deref() == Some("human"))
            .last();
        out.push(PairReviewItem {
            paper,
            ai_decision: ai.map(|e| e.decision.clone()),
            ai_rationale: ai.and_then(|e| e.rationale.clone()),
            ai_model: ai.and_then(|e| e.model.clone()),
            human_decision: human.map(|e| e.decision.clone()),
            human_rationale: human.and_then(|e| e.rationale.clone()),
        });
    }
    Ok(out)
}

/// Papers awaiting human pair-review decision (any phase, has AI screening, no human override).
pub async fn count_pair_review_pending(pool: &DbPool, review_id: &str) -> anyhow::Result<usize> {
    let mut total = 0usize;
    for phase in ["title", "abstract", "fulltext"] {
        let items = list_pair_review_items(pool, review_id, phase).await?;
        total += items
            .iter()
            .filter(|i| i.human_decision.is_none() && i.ai_decision.is_some())
            .count();
    }
    Ok(total)
}

/// Human decision overrides AI; records screening_event with model = "human".
pub async fn apply_human_screening_decision(
    pool: &DbPool,
    paper_id: &str,
    phase: &str,
    decision: &str,
    rationale: Option<&str>,
) -> anyhow::Result<Paper> {
    let decision = decision.to_lowercase();
    if decision != "include" && decision != "exclude" {
        anyhow::bail!("decision must be include or exclude");
    }

    let (new_state, ex_phase, ex_reason): (&str, Option<&str>, Option<&str>) = match (phase, decision.as_str())
    {
        ("title", "include") => ("title_passed", None, None),
        ("title", "exclude") => ("excluded", Some("title"), rationale),
        ("abstract", "include") => ("abstract_passed", None, None),
        ("abstract", "exclude") => ("excluded", Some("abstract"), rationale),
        ("fulltext", "include") => ("included", None, None),
        ("fulltext", "exclude") => ("excluded", Some("fulltext"), rationale),
        _ => anyhow::bail!("invalid phase: {phase}"),
    };

    update_paper_state(pool, paper_id, new_state, ex_phase, ex_reason).await?;
    insert_screening_event(
        pool,
        paper_id,
        phase,
        &decision,
        Some("human"),
        rationale,
    )
    .await?;

    get_paper_by_id(pool, paper_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("paper not found after update"))
}

// ── Settings ──────────────────────────────────────────────────────────────────

pub async fn get_setting(pool: &DbPool, key: &str) -> anyhow::Result<Option<String>> {
    let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|(v,)| v))
}

pub async fn set_setting(pool: &DbPool, key: &str, value: &str) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

// ── Checkpoints ───────────────────────────────────────────────────────────────

pub async fn insert_checkpoint(
    pool: &DbPool,
    review_id: &str,
    message_id: Option<&str>,
    label: &str,
    paper_counts: &str,
    state_snapshot: &str,
) -> anyhow::Result<Checkpoint> {
    let id = new_id();
    let ts = now();
    sqlx::query(
        "INSERT INTO checkpoints (id, review_id, message_id, label, paper_counts, state_snapshot, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(review_id)
    .bind(message_id)
    .bind(label)
    .bind(paper_counts)
    .bind(state_snapshot)
    .bind(&ts)
    .execute(pool)
    .await?;
    let row = sqlx::query_as::<_, Checkpoint>("SELECT * FROM checkpoints WHERE id = ?")
        .bind(&id)
        .fetch_one(pool)
        .await?;
    Ok(row)
}

#[allow(dead_code)]
pub async fn list_checkpoints(pool: &DbPool, review_id: &str) -> anyhow::Result<Vec<Checkpoint>> {
    let rows = sqlx::query_as::<_, Checkpoint>(
        "SELECT * FROM checkpoints WHERE review_id = ? ORDER BY created_at ASC",
    )
    .bind(review_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn insert_screening_event(
    pool: &DbPool,
    paper_id: &str,
    phase: &str,
    decision: &str,
    model: Option<&str>,
    rationale: Option<&str>,
) -> anyhow::Result<()> {
    let id = new_id();
    let ts = now();
    sqlx::query(
        "INSERT INTO screening_events (id, paper_id, phase, decision, model, rationale, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(paper_id)
    .bind(phase)
    .bind(decision)
    .bind(model)
    .bind(rationale)
    .bind(&ts)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_checkpoint(pool: &DbPool, id: &str) -> anyhow::Result<Option<Checkpoint>> {
    let row = sqlx::query_as::<_, Checkpoint>("SELECT * FROM checkpoints WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

// ── PDF chunks ────────────────────────────────────────────────────────────────

pub async fn insert_pdf_chunk(
    pool: &DbPool,
    paper_id: &str,
    chunk_idx: i64,
    child_text: &str,
    parent_idx: i64,
    parent_text: &str,
    embedding: Option<&[u8]>,
) -> anyhow::Result<()> {
    let id = new_id();
    sqlx::query(
        "INSERT OR REPLACE INTO pdf_chunks (id, paper_id, chunk_idx, text, embedding, parent_idx, parent_text) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(paper_id)
    .bind(chunk_idx)
    .bind(child_text)
    .bind(embedding)
    .bind(parent_idx)
    .bind(parent_text)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_chunks_by_paper(
    pool: &DbPool,
    paper_id: &str,
) -> anyhow::Result<Vec<PdfChunk>> {
    let rows = sqlx::query_as::<_, PdfChunk>(
        "SELECT * FROM pdf_chunks WHERE paper_id = ? ORDER BY chunk_idx ASC",
    )
    .bind(paper_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn has_chunks(pool: &DbPool, paper_id: &str) -> anyhow::Result<bool> {
    let row: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM pdf_chunks WHERE paper_id = ?")
            .bind(paper_id)
            .fetch_one(pool)
            .await?;
    Ok(row.0 > 0)
}

pub async fn update_paper_pdf_path(
    pool: &DbPool,
    paper_id: &str,
    pdf_path: &str,
) -> anyhow::Result<()> {
    sqlx::query("UPDATE papers SET pdf_path = ? WHERE id = ?")
        .bind(pdf_path)
        .bind(paper_id)
        .execute(pool)
        .await?;
    Ok(())
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::SqlitePool;

    async fn test_pool() -> DbPool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn test_review_crud() {
        let pool = test_pool().await;
        let r = create_review(&pool, "My Review", "/tmp/proj", None, None).await.unwrap();
        assert_eq!(r.phase, "setup");

        let fetched = get_review(&pool, &r.id).await.unwrap().unwrap();
        assert_eq!(fetched.name, "My Review");

        let list = list_reviews(&pool).await.unwrap();
        assert_eq!(list.len(), 1);

        update_review_phase(&pool, &r.id, "screening").await.unwrap();
        let updated = get_review(&pool, &r.id).await.unwrap().unwrap();
        assert_eq!(updated.phase, "screening");
        assert!(updated.updated_at >= r.updated_at);
    }

    #[tokio::test]
    async fn test_message_ordering() {
        let pool = test_pool().await;
        let r = create_review(&pool, "R", "/p", None, None).await.unwrap();

        insert_message(&pool, &r.id, "user", 2, "[]").await.unwrap();
        insert_message(&pool, &r.id, "assistant", 0, "[]").await.unwrap();
        insert_message(&pool, &r.id, "user", 1, "[]").await.unwrap();

        let msgs = list_messages(&pool, &r.id).await.unwrap();
        assert_eq!(msgs.iter().map(|m| m.turn_index).collect::<Vec<_>>(), vec![0, 1, 2]);
    }

    #[tokio::test]
    async fn test_paper_upsert_idempotent() {
        let pool = test_pool().await;
        let r = create_review(&pool, "R", "/p", None, None).await.unwrap();

        let p = NewPaper {
            review_id: r.id.clone(),
            source: "openalex".into(),
            source_id: "W123".into(),
            title: "Original Title".into(),
            authors: "[]".into(),
            year: Some(2020),
            abstract_text: None,
            doi: None,
            citations: None,
            oa_url: None,
        };
        upsert_paper(&pool, &p).await.unwrap();

        let p2 = NewPaper { title: "Updated Title".into(), ..p };
        let result = upsert_paper(&pool, &p2).await.unwrap();
        assert_eq!(result.title, "Updated Title");

        let all = get_papers_by_state(&pool, &r.id, None).await.unwrap();
        assert_eq!(all.len(), 1);
    }

    #[tokio::test]
    async fn test_paper_state_filter() {
        let pool = test_pool().await;
        let r = create_review(&pool, "R", "/p", None, None).await.unwrap();

        for i in 0..3u32 {
            let p = NewPaper {
                review_id: r.id.clone(),
                source: "openalex".into(),
                source_id: format!("W{i}"),
                title: format!("Paper {i}"),
                authors: "[]".into(),
                year: None,
                abstract_text: None,
                doi: None,
                citations: None,
                oa_url: None,
            };
            upsert_paper(&pool, &p).await.unwrap();
        }

        let all = get_papers_by_state(&pool, &r.id, None).await.unwrap();
        let first_id = all[0].id.clone();
        update_paper_state(&pool, &first_id, "included", None, None).await.unwrap();

        let included = get_papers_by_state(&pool, &r.id, Some("included")).await.unwrap();
        assert_eq!(included.len(), 1);
        assert_eq!(included[0].id, first_id);
    }

    #[tokio::test]
    async fn test_settings_round_trip() {
        let pool = test_pool().await;

        set_setting(&pool, "model", "llama3").await.unwrap();
        let v = get_setting(&pool, "model").await.unwrap();
        assert_eq!(v.as_deref(), Some("llama3"));

        set_setting(&pool, "model", "mistral").await.unwrap();
        let v2 = get_setting(&pool, "model").await.unwrap();
        assert_eq!(v2.as_deref(), Some("mistral"));

        let missing = get_setting(&pool, "nonexistent").await.unwrap();
        assert!(missing.is_none());
    }

    #[tokio::test]
    async fn test_checkpoint_round_trip() {
        let pool = test_pool().await;
        let r = create_review(&pool, "R", "/p", None, None).await.unwrap();

        insert_checkpoint(&pool, &r.id, None, "start", "{}", "{}").await.unwrap();
        insert_checkpoint(&pool, &r.id, None, "mid", "{}", "{}").await.unwrap();

        let cps = list_checkpoints(&pool, &r.id).await.unwrap();
        assert_eq!(cps.len(), 2);
        assert_eq!(cps[0].label, "start");
        assert_eq!(cps[1].label, "mid");
    }
}
