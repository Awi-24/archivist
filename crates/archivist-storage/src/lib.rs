use archivist_core::{
    types::{NewReview, Query, Record, Review},
    ArchivistError, ScreeningEvent,
};
use chrono::{DateTime, Utc};
use sqlx::{sqlite::SqlitePoolOptions, Row};
use uuid::Uuid;

/// A screening event joined with its record's title — used for audit log export.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ScreeningEventLog {
    pub record_id:    Uuid,
    pub record_title: String,
    pub phase:        String,
    pub decision:     String,
    pub model:        Option<String>,
    pub rationale:    Option<String>,
    pub created_at:   DateTime<Utc>,
}

// Re-export so dependent crates don't need to depend on sqlx directly.
pub use sqlx::SqlitePool;

/// In-memory SQLite pool with migrations applied. Useful for tests.
pub async fn connect_memory() -> Result<SqlitePool, ArchivistError> {
    let pool = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;
    Ok(pool)
}

pub async fn connect(db_path: &str) -> Result<SqlitePool, ArchivistError> {
    // `mode=rwc` creates the file if it doesn't exist
    let url = format!("sqlite://{}?mode=rwc", db_path);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&url)
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    Ok(pool)
}

// ── Reviews ──────────────────────────────────────────────────────────────────

pub async fn create_review(pool: &SqlitePool, new: &NewReview) -> Result<Review, ArchivistError> {
    let review = Review {
        id: Uuid::new_v4(),
        title: new.title.clone(),
        research_question: new.research_question.clone(),
        inclusion_criteria: new.inclusion_criteria.clone(),
        exclusion_criteria: new.exclusion_criteria.clone(),
        created_at: Utc::now(),
    };

    let id = review.id.to_string();
    let inclusion = serde_json::to_string(&review.inclusion_criteria)?;
    let exclusion = serde_json::to_string(&review.exclusion_criteria)?;
    let created_at = review.created_at.to_rfc3339();

    sqlx::query(
        "INSERT INTO reviews
            (id, title, research_question, inclusion_criteria, exclusion_criteria, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&review.title)
    .bind(&review.research_question)
    .bind(&inclusion)
    .bind(&exclusion)
    .bind(&created_at)
    .execute(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    Ok(review)
}

pub async fn list_reviews(pool: &SqlitePool) -> Result<Vec<Review>, ArchivistError> {
    let rows = sqlx::query(
        "SELECT id, title, research_question, inclusion_criteria, exclusion_criteria, created_at
         FROM reviews
         ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    rows.into_iter()
        .map(|row| {
            let id: String = row.get("id");
            let inclusion_json: String = row.get("inclusion_criteria");
            let exclusion_json: String = row.get("exclusion_criteria");
            let created_at_str: String = row.get("created_at");

            Ok(Review {
                id: Uuid::parse_str(&id)
                    .map_err(|e| ArchivistError::Other(e.to_string()))?,
                title: row.get("title"),
                research_question: row.get("research_question"),
                inclusion_criteria: serde_json::from_str(&inclusion_json)?,
                exclusion_criteria: serde_json::from_str(&exclusion_json)?,
                created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
                    .map_err(|e| ArchivistError::Other(e.to_string()))?
                    .with_timezone(&Utc),
            })
        })
        .collect()
}

pub async fn get_review(pool: &SqlitePool, id: Uuid) -> Result<Option<Review>, ArchivistError> {
    let id_str = id.to_string();
    let row = sqlx::query(
        "SELECT id, title, research_question, inclusion_criteria, exclusion_criteria, created_at
         FROM reviews WHERE id = ?",
    )
    .bind(&id_str)
    .fetch_optional(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    match row {
        None => Ok(None),
        Some(row) => {
            let inclusion_json: String = row.get("inclusion_criteria");
            let exclusion_json: String = row.get("exclusion_criteria");
            let created_at_str: String = row.get("created_at");

            Ok(Some(Review {
                id,
                title: row.get("title"),
                research_question: row.get("research_question"),
                inclusion_criteria: serde_json::from_str(&inclusion_json)?,
                exclusion_criteria: serde_json::from_str(&exclusion_json)?,
                created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
                    .map_err(|e| ArchivistError::Other(e.to_string()))?
                    .with_timezone(&Utc),
            }))
        }
    }
}

// ── Queries ───────────────────────────────────────────────────────────────────

pub async fn create_query(
    pool: &SqlitePool,
    review_id: Uuid,
    source: &str,
    expression: &str,
) -> Result<Query, ArchivistError> {
    let query = Query {
        id: Uuid::new_v4(),
        review_id,
        source: source.to_string(),
        expression: expression.to_string(),
        executed_at: None,
        result_count: None,
    };

    sqlx::query(
        "INSERT INTO queries (id, review_id, source, expression) VALUES (?, ?, ?, ?)",
    )
    .bind(query.id.to_string())
    .bind(review_id.to_string())
    .bind(&query.source)
    .bind(&query.expression)
    .execute(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    Ok(query)
}

pub async fn mark_query_done(
    pool: &SqlitePool,
    query_id: Uuid,
    result_count: i64,
) -> Result<(), ArchivistError> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE queries SET executed_at = ?, result_count = ? WHERE id = ?",
    )
    .bind(&now)
    .bind(result_count)
    .bind(query_id.to_string())
    .execute(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    Ok(())
}

// ── Records ───────────────────────────────────────────────────────────────────

/// Inserts records using INSERT OR IGNORE (both unique indexes handle deduplication).
/// Returns (inserted, skipped).
pub async fn save_records(
    pool: &SqlitePool,
    records: &[Record],
) -> Result<(usize, usize), ArchivistError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    let mut inserted = 0usize;
    let mut skipped = 0usize;

    for rec in records {
        let authors_json = serde_json::to_string(&rec.authors)?;
        let created_at = rec.created_at.to_rfc3339();

        let result = sqlx::query(
            "INSERT OR IGNORE INTO records
                (id, review_id, title, authors, year, doi, abstract_text,
                 source, source_id, screening_state, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(rec.id.to_string())
        .bind(rec.review_id.to_string())
        .bind(&rec.title)
        .bind(&authors_json)
        .bind(rec.year)
        .bind(&rec.doi)
        .bind(&rec.abstract_text)
        .bind(&rec.source)
        .bind(&rec.source_id)
        .bind(&rec.screening_state)
        .bind(&created_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;

        if result.rows_affected() > 0 {
            inserted += 1;
        } else {
            skipped += 1;
        }
    }

    tx.commit()
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    Ok((inserted, skipped))
}

/// Returns counts per screening_state for a review, sorted by state name.
pub async fn count_records_by_state(
    pool: &SqlitePool,
    review_id: Uuid,
) -> Result<Vec<(String, i64)>, ArchivistError> {
    let rows = sqlx::query(
        "SELECT screening_state, COUNT(*) as cnt
         FROM records WHERE review_id = ?
         GROUP BY screening_state
         ORDER BY screening_state",
    )
    .bind(review_id.to_string())
    .fetch_all(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    Ok(rows
        .into_iter()
        .map(|r| (r.get::<String, _>("screening_state"), r.get::<i64, _>("cnt")))
        .collect())
}

// ── Screening ─────────────────────────────────────────────────────────────────

/// Returns all records for a review that are currently in the given state.
pub async fn get_records_by_state(
    pool: &SqlitePool,
    review_id: Uuid,
    state: &str,
) -> Result<Vec<Record>, ArchivistError> {
    let rows = sqlx::query(
        "SELECT id, review_id, title, authors, year, doi, abstract_text,
                source, source_id, screening_state, created_at
         FROM records
         WHERE review_id = ? AND screening_state = ?
         ORDER BY created_at",
    )
    .bind(review_id.to_string())
    .bind(state)
    .fetch_all(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    rows.into_iter().map(row_to_record).collect()
}

/// Returns records in any of the given states (for multi-state queries like T2).
pub async fn get_records_by_states(
    pool: &SqlitePool,
    review_id: Uuid,
    states: &[&str],
) -> Result<Vec<Record>, ArchivistError> {
    if states.is_empty() {
        return Ok(vec![]);
    }
    let placeholders = states.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
    let sql = format!(
        "SELECT id, review_id, title, authors, year, doi, abstract_text,
                source, source_id, screening_state, created_at
         FROM records
         WHERE review_id = ? AND screening_state IN ({})
         ORDER BY created_at",
        placeholders
    );

    let mut query = sqlx::query(&sql).bind(review_id.to_string());
    for s in states {
        query = query.bind(*s);
    }

    let rows = query
        .fetch_all(pool)
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    rows.into_iter().map(row_to_record).collect()
}

pub async fn update_record_state(
    pool: &SqlitePool,
    record_id: Uuid,
    new_state: &str,
) -> Result<(), ArchivistError> {
    sqlx::query("UPDATE records SET screening_state = ? WHERE id = ?")
        .bind(new_state)
        .bind(record_id.to_string())
        .execute(pool)
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;
    Ok(())
}

pub async fn save_screening_event(
    pool: &SqlitePool,
    event: &ScreeningEvent,
) -> Result<(), ArchivistError> {
    let id = Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO screening_events (id, record_id, phase, decision, model, rationale, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(event.record_id.to_string())
    .bind(event.phase.as_str())
    .bind(event.decision.as_str())
    .bind(&event.model)
    .bind(&event.rationale)
    .bind(&created_at)
    .execute(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    Ok(())
}

// ── Audit log ─────────────────────────────────────────────────────────────────

pub async fn get_screening_events(
    pool: &SqlitePool,
    review_id: Uuid,
) -> Result<Vec<ScreeningEventLog>, ArchivistError> {
    let rows = sqlx::query(
        "SELECT se.record_id, r.title, se.phase, se.decision, se.model, se.rationale, se.created_at
         FROM screening_events se
         JOIN records r ON r.id = se.record_id
         WHERE r.review_id = ?
         ORDER BY se.created_at",
    )
    .bind(review_id.to_string())
    .fetch_all(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    rows.into_iter()
        .map(|row| {
            let id_str: String    = row.get("record_id");
            let created_at_str: String = row.get("created_at");
            Ok(ScreeningEventLog {
                record_id:    Uuid::parse_str(&id_str).map_err(|e| ArchivistError::Other(e.to_string()))?,
                record_title: row.get("title"),
                phase:        row.get("phase"),
                decision:     row.get("decision"),
                model:        row.get("model"),
                rationale:    row.get("rationale"),
                created_at:   chrono::DateTime::parse_from_rfc3339(&created_at_str)
                    .map_err(|e| ArchivistError::Other(e.to_string()))?
                    .with_timezone(&Utc),
            })
        })
        .collect()
}

// ── PDF acquisitions ──────────────────────────────────────────────────────────

pub async fn save_pdf_acquisition(
    pool: &SqlitePool,
    id: Uuid,
    record_id: Uuid,
    pdf_url: Option<&str>,
    local_path: Option<&str>,
    status: &str,
    error_msg: Option<&str>,
) -> Result<(), ArchivistError> {
    sqlx::query(
        "INSERT INTO pdf_acquisitions (id, record_id, pdf_url, local_path, status, error_msg)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT(record_id) DO UPDATE SET
           pdf_url = excluded.pdf_url,
           local_path = excluded.local_path,
           status = excluded.status,
           error_msg = excluded.error_msg",
    )
    .bind(id.to_string())
    .bind(record_id.to_string())
    .bind(pdf_url)
    .bind(local_path)
    .bind(status)
    .bind(error_msg)
    .execute(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;
    Ok(())
}

/// Returns (record_id, local_path) for all successfully downloaded PDFs in a review.
pub async fn get_downloaded_pdfs(
    pool: &SqlitePool,
    review_id: Uuid,
) -> Result<Vec<(Uuid, String)>, ArchivistError> {
    let rows = sqlx::query(
        "SELECT pa.record_id, pa.local_path
         FROM pdf_acquisitions pa
         JOIN records r ON r.id = pa.record_id
         WHERE r.review_id = ? AND pa.status = 'downloaded' AND pa.local_path IS NOT NULL",
    )
    .bind(review_id.to_string())
    .fetch_all(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    rows.into_iter()
        .map(|row| {
            let id_str: String = row.get("record_id");
            let path: String = row.get("local_path");
            let id = Uuid::parse_str(&id_str).map_err(|e| ArchivistError::Other(e.to_string()))?;
            Ok((id, path))
        })
        .collect()
}

// ── Text chunks ───────────────────────────────────────────────────────────────

/// Batch-inserts text chunks for a record, replacing any existing ones.
pub async fn save_text_chunks(
    pool: &SqlitePool,
    record_id: Uuid,
    chunks: &[(usize, String, Option<Vec<u8>>)],
) -> Result<(), ArchivistError> {
    let mut tx = pool.begin().await.map_err(|e| ArchivistError::Storage(e.to_string()))?;

    // Clear existing chunks for this record first
    sqlx::query("DELETE FROM text_chunks WHERE record_id = ?")
        .bind(record_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    let now = Utc::now().to_rfc3339();
    for (idx, content, embedding) in chunks {
        sqlx::query(
            "INSERT INTO text_chunks (id, record_id, chunk_index, content, embedding, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(record_id.to_string())
        .bind(*idx as i64)
        .bind(content)
        .bind(embedding.as_deref())
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|e| ArchivistError::Storage(e.to_string()))?;
    }

    tx.commit().await.map_err(|e| ArchivistError::Storage(e.to_string()))?;
    Ok(())
}

/// Returns (content, embedding_bytes) for all chunks of a record, ordered by chunk_index.
pub async fn get_chunks_for_record(
    pool: &SqlitePool,
    record_id: Uuid,
) -> Result<Vec<(String, Option<Vec<u8>>)>, ArchivistError> {
    let rows = sqlx::query(
        "SELECT content, embedding FROM text_chunks
         WHERE record_id = ? ORDER BY chunk_index",
    )
    .bind(record_id.to_string())
    .fetch_all(pool)
    .await
    .map_err(|e| ArchivistError::Storage(e.to_string()))?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let content: String = row.get("content");
            let embedding: Option<Vec<u8>> = row.get("embedding");
            (content, embedding)
        })
        .collect())
}

// ── Internal helpers ──────────────────────────────────────────────────────────

fn row_to_record(row: sqlx::sqlite::SqliteRow) -> Result<Record, ArchivistError> {
    let id: String = row.get("id");
    let review_id: String = row.get("review_id");
    let authors_json: String = row.get("authors");
    let created_at_str: String = row.get("created_at");

    Ok(Record {
        id: Uuid::parse_str(&id).map_err(|e| ArchivistError::Other(e.to_string()))?,
        review_id: Uuid::parse_str(&review_id).map_err(|e| ArchivistError::Other(e.to_string()))?,
        title: row.get("title"),
        authors: serde_json::from_str(&authors_json)?,
        year: row.get("year"),
        doi: row.get("doi"),
        abstract_text: row.get("abstract_text"),
        source: row.get("source"),
        source_id: row.get("source_id"),
        screening_state: row.get("screening_state"),
        created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| ArchivistError::Other(e.to_string()))?
            .with_timezone(&Utc),
    })
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use archivist_core::ScreeningState;

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        pool
    }

    fn make_record(review_id: Uuid, title: &str, doi: Option<&str>, source_id: &str) -> Record {
        Record {
            id: Uuid::new_v4(),
            review_id,
            title: title.to_string(),
            authors: vec!["Author A".to_string()],
            year: Some(2024),
            doi: doi.map(|d| d.to_string()),
            abstract_text: Some("Abstract text.".to_string()),
            source: "test".to_string(),
            source_id: source_id.to_string(),
            screening_state: ScreeningState::Identified.as_str().to_string(),
            created_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn create_and_list_reviews() {
        let pool = test_pool().await;
        let new = NewReview {
            title: "Test Review".to_string(),
            research_question: "Does X affect Y?".to_string(),
            inclusion_criteria: vec!["RCT".to_string()],
            exclusion_criteria: vec!["duplicates".to_string()],
        };

        let review = create_review(&pool, &new).await.unwrap();
        assert_eq!(review.title, "Test Review");

        let list = list_reviews(&pool).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, review.id);

        let fetched = get_review(&pool, review.id).await.unwrap().unwrap();
        assert_eq!(fetched.research_question, "Does X affect Y?");
    }

    #[tokio::test]
    async fn save_records_and_dedup_by_doi() {
        let pool = test_pool().await;

        let review = create_review(
            &pool,
            &NewReview {
                title: "Dedup Test".to_string(),
                research_question: "?".to_string(),
                inclusion_criteria: vec![],
                exclusion_criteria: vec![],
            },
        )
        .await
        .unwrap();

        let rid = review.id;

        // 3 records: r1 and r2 share a DOI, r3 is unique
        let records = vec![
            make_record(rid, "Paper A", Some("10.1234/a"), "src-001"),
            make_record(rid, "Paper B", Some("10.1234/a"), "src-002"), // same DOI as A
            make_record(rid, "Paper C", Some("10.9999/c"), "src-003"),
        ];

        let (inserted, skipped) = save_records(&pool, &records).await.unwrap();
        assert_eq!(inserted, 2, "should insert 2 (B is a DOI duplicate of A)");
        assert_eq!(skipped, 1);

        // Re-importing the same source_id should also be skipped
        let same_again = vec![make_record(rid, "Paper C again", None, "src-003")];
        let (ins2, skip2) = save_records(&pool, &same_again).await.unwrap();
        assert_eq!(ins2, 0);
        assert_eq!(skip2, 1);

        let counts = count_records_by_state(&pool, rid).await.unwrap();
        let total: i64 = counts.iter().map(|(_, c)| c).sum();
        assert_eq!(total, 2);
    }

    #[tokio::test]
    async fn create_query_and_mark_done() {
        let pool = test_pool().await;

        let review = create_review(
            &pool,
            &NewReview {
                title: "Query Test".to_string(),
                research_question: "?".to_string(),
                inclusion_criteria: vec![],
                exclusion_criteria: vec![],
            },
        )
        .await
        .unwrap();

        let q = create_query(&pool, review.id, "openalex", "deep learning retinopathy")
            .await
            .unwrap();

        assert_eq!(q.source, "openalex");
        assert!(q.executed_at.is_none());

        mark_query_done(&pool, q.id, 1234).await.unwrap();
        // Verify by re-querying (no direct get_query yet, but the function shouldn't error)
    }
}
