use super::{models::*, DbPool};


fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

// ── Reviews ──────────────────────────────────────────────────────────────────

pub async fn create_review(pool: &DbPool, name: &str, project_dir: &str) -> anyhow::Result<Review> {
    let id = new_id();
    let ts = now();
    sqlx::query(
        "INSERT INTO reviews (id, name, project_dir, phase, created_at, updated_at) \
         VALUES (?, ?, ?, 'setup', ?, ?)",
    )
    .bind(&id)
    .bind(name)
    .bind(project_dir)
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
        let r = create_review(&pool, "My Review", "/tmp/proj").await.unwrap();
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
        let r = create_review(&pool, "R", "/p").await.unwrap();

        insert_message(&pool, &r.id, "user", 2, "[]").await.unwrap();
        insert_message(&pool, &r.id, "assistant", 0, "[]").await.unwrap();
        insert_message(&pool, &r.id, "user", 1, "[]").await.unwrap();

        let msgs = list_messages(&pool, &r.id).await.unwrap();
        assert_eq!(msgs.iter().map(|m| m.turn_index).collect::<Vec<_>>(), vec![0, 1, 2]);
    }

    #[tokio::test]
    async fn test_paper_upsert_idempotent() {
        let pool = test_pool().await;
        let r = create_review(&pool, "R", "/p").await.unwrap();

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
        let r = create_review(&pool, "R", "/p").await.unwrap();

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
        let r = create_review(&pool, "R", "/p").await.unwrap();

        insert_checkpoint(&pool, &r.id, None, "start", "{}", "{}").await.unwrap();
        insert_checkpoint(&pool, &r.id, None, "mid", "{}", "{}").await.unwrap();

        let cps = list_checkpoints(&pool, &r.id).await.unwrap();
        assert_eq!(cps.len(), 2);
        assert_eq!(cps[0].label, "start");
        assert_eq!(cps[1].label, "mid");
    }
}
