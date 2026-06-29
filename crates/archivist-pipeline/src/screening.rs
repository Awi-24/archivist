use archivist_core::{
    traits::{ChatMessage, ChatRequest, LlmProvider, Role},
    types::{Record, Review},
    ArchivistError, ScreeningDecision, ScreeningEvent, ScreeningPhase, ScreeningState,
};
use archivist_core::Embedder;
use archivist_rag::{bytes_to_embedding, top_k_chunks};
use archivist_storage::SqlitePool;
use serde::Deserialize;

// ── Public result type ────────────────────────────────────────────────────────

#[derive(Debug, Default, serde::Serialize)]
pub struct ScreeningReport {
    pub total: usize,
    pub included: usize,
    pub excluded: usize,
    pub uncertain: usize,
    pub errors: usize,
}

// ── LLM response parsing ──────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Judgment {
    decision: String,
    rationale: String,
}

/// Parses the LLM's response, which should be a JSON object.
/// Falls back gracefully if the model added markdown fences or extra text.
fn parse_judgment(raw: &str) -> (ScreeningDecision, String) {
    let json = extract_json(raw);
    if let Ok(j) = serde_json::from_str::<Judgment>(json) {
        let decision = match j.decision.to_lowercase().as_str() {
            "include" => ScreeningDecision::Include,
            "exclude" => ScreeningDecision::Exclude,
            _          => ScreeningDecision::Uncertain,
        };
        return (decision, j.rationale);
    }

    // Fallback: keyword scan on raw text
    let lower = raw.to_lowercase();
    let decision = if lower.contains("\"exclude\"") || lower.starts_with("exclude") {
        ScreeningDecision::Exclude
    } else if lower.contains("\"include\"") || lower.starts_with("include") {
        ScreeningDecision::Include
    } else {
        ScreeningDecision::Uncertain
    };
    (decision, format!("[parse fallback] {}", raw.chars().take(200).collect::<String>()))
}

/// Strip optional markdown code fences that some models add despite the JSON format instruction.
fn extract_json(s: &str) -> &str {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix("```") {
        // Skip optional language tag (e.g. "json\n")
        let rest = rest.trim_start_matches("json").trim_start_matches('\n');
        if let Some(end) = rest.rfind("```") {
            return rest[..end].trim();
        }
    }
    s
}

// ── Prompt builders ───────────────────────────────────────────────────────────

fn criteria_block(items: &[String]) -> String {
    if items.is_empty() {
        return "None specified.".to_string();
    }
    items.iter().map(|c| format!("- {}", c)).collect::<Vec<_>>().join("\n")
}

fn system_prompt(review: &Review, phase: ScreeningPhase) -> String {
    let stage = match phase {
        ScreeningPhase::Title    => "title only (no abstract available at this stage)",
        ScreeningPhase::Abstract => "title and abstract",
        _                        => "the provided text",
    };
    let leniency = match phase {
        // T1: cast a wide net — exclude only the obviously irrelevant
        ScreeningPhase::Title    => "Be LENIENT. Prefer \"uncertain\" over \"exclude\" when in doubt — the abstract will clarify. Only exclude articles whose title clearly indicates they are off-topic.",
        // T2: more discriminating, but still cautious
        ScreeningPhase::Abstract => "Be BALANCED. Exclude if the abstract clearly shows the article does not meet the criteria. Mark \"uncertain\" if you are not sure — full-text will decide.",
        _                        => "",
    };

    format!(
        "You are a systematic literature review screener following PRISMA methodology.\n\
         You will evaluate an article based on its {stage}.\n\n\
         Research question: {q}\n\n\
         Inclusion criteria:\n{inc}\n\n\
         Exclusion criteria:\n{exc}\n\n\
         {leniency}\n\n\
         Respond ONLY with a JSON object in exactly this format:\n\
         {{\"decision\": \"include\" | \"exclude\" | \"uncertain\", \"rationale\": \"one concise sentence\"}}",
        stage = stage,
        q     = review.research_question,
        inc   = criteria_block(&review.inclusion_criteria),
        exc   = criteria_block(&review.exclusion_criteria),
        leniency = leniency,
    )
}

fn title_user_message(record: &Record) -> String {
    format!(
        "Title: {}\nYear: {}",
        record.title,
        record.year.map(|y| y.to_string()).unwrap_or_else(|| "unknown".to_string())
    )
}

fn abstract_user_message(record: &Record) -> String {
    let abstract_text = record
        .abstract_text
        .as_deref()
        .unwrap_or("[No abstract available]");
    format!(
        "Title: {}\nYear: {}\n\nAbstract:\n{}",
        record.title,
        record.year.map(|y| y.to_string()).unwrap_or_else(|| "unknown".to_string()),
        abstract_text
    )
}

// ── Core screening logic ──────────────────────────────────────────────────────

async fn screen_record(
    pool: &SqlitePool,
    review: &Review,
    record: &Record,
    provider: &dyn LlmProvider,
    phase: ScreeningPhase,
    on_progress: &(dyn Fn(usize, usize, &str, &str) + Sync),
    index: usize,
    total: usize,
) -> Result<ScreeningDecision, ArchivistError> {
    let user_content = match phase {
        ScreeningPhase::Title    => title_user_message(record),
        ScreeningPhase::Abstract => abstract_user_message(record),
        _                        => title_user_message(record),
    };

    let req = ChatRequest {
        system: system_prompt(review, phase.clone()),
        messages: vec![ChatMessage { role: Role::User, content: user_content }],
        max_tokens: 256,
    };

    let resp = provider.complete(req).await?;
    let (decision, rationale) = parse_judgment(&resp.content);

    let new_state = match (&phase, &decision) {
        (ScreeningPhase::Title, ScreeningDecision::Include)  => ScreeningState::TitleInclude,
        (ScreeningPhase::Title, ScreeningDecision::Exclude)  => ScreeningState::TitleExclude,
        (ScreeningPhase::Title, ScreeningDecision::Uncertain) => ScreeningState::TitleUncertain,
        (ScreeningPhase::Abstract, ScreeningDecision::Include)   => ScreeningState::AbstractInclude,
        (ScreeningPhase::Abstract, ScreeningDecision::Exclude)   => ScreeningState::AbstractExclude,
        (ScreeningPhase::Abstract, ScreeningDecision::Uncertain) => ScreeningState::AbstractUncertain,
        // T3: uncertain at full-text → include (PRISMA: don't miss a hit)
        (ScreeningPhase::Fulltext, ScreeningDecision::Include)   => ScreeningState::Included,
        (ScreeningPhase::Fulltext, ScreeningDecision::Exclude)   => ScreeningState::Excluded,
        (ScreeningPhase::Fulltext, ScreeningDecision::Uncertain) => ScreeningState::Included,
        _ => ScreeningState::Identified,
    };

    let label = match &decision {
        ScreeningDecision::Include  => "INCLUDE",
        ScreeningDecision::Exclude  => "EXCLUDE",
        ScreeningDecision::Uncertain => "UNCERTAIN",
    };
    on_progress(index, total, &record.title, label);

    let event = ScreeningEvent {
        record_id: record.id,
        phase,
        decision: decision.clone(),
        model: Some(provider.model_id().to_string()),
        rationale: Some(rationale),
    };

    archivist_storage::save_screening_event(pool, &event).await?;
    archivist_storage::update_record_state(pool, record.id, new_state.as_str()).await?;

    Ok(decision)
}

// ── Public API ────────────────────────────────────────────────────────────────

/// T1 — screen all `Identified` records by title.
pub async fn screen_titles(
    pool: &SqlitePool,
    review: &Review,
    provider: &dyn LlmProvider,
    on_progress: impl Fn(usize, usize, &str, &str) + Send + Sync,
) -> Result<ScreeningReport, ArchivistError> {
    let records = archivist_storage::get_records_by_state(
        pool,
        review.id,
        ScreeningState::Identified.as_str(),
    )
    .await?;

    let mut report = ScreeningReport { total: records.len(), ..Default::default() };

    for (i, record) in records.iter().enumerate() {
        match screen_record(pool, review, record, provider, ScreeningPhase::Title, &on_progress, i + 1, report.total).await {
            Ok(ScreeningDecision::Include)   => report.included += 1,
            Ok(ScreeningDecision::Exclude)   => report.excluded += 1,
            Ok(ScreeningDecision::Uncertain) => report.uncertain += 1,
            Err(e) => {
                eprintln!("[screen] error on record {}: {}", record.id, e);
                report.errors += 1;
            }
        }
    }

    Ok(report)
}

/// T3 — RAG-assisted full-text screening for `FulltextFetched` records.
///
/// For each record, the top-k most relevant text chunks are retrieved by cosine
/// similarity against the review query embedding, then sent to the LLM for a
/// final include/exclude decision.
pub async fn screen_fulltext(
    pool: &SqlitePool,
    review: &Review,
    provider: &dyn LlmProvider,
    embedder: &dyn Embedder,
    on_progress: impl Fn(usize, usize, &str, &str) + Send + Sync,
) -> Result<ScreeningReport, ArchivistError> {
    const TOP_K: usize = 5;

    let records = archivist_storage::get_records_by_state(
        pool,
        review.id,
        ScreeningState::FulltextFetched.as_str(),
    )
    .await?;

    let mut report = ScreeningReport { total: records.len(), ..Default::default() };

    // Embed the review query once and reuse across all records
    let query_text = archivist_rag::rag_query(review);
    let query_emb = embedder
        .embed(&query_text)
        .await
        .map_err(|e| ArchivistError::Llm(format!("query embedding: {}", e)))?;

    for (i, record) in records.iter().enumerate() {
        match screen_fulltext_record(
            pool, review, record, provider,
            &query_emb, TOP_K,
            &on_progress, i + 1, report.total,
        )
        .await
        {
            Ok(ScreeningDecision::Include | ScreeningDecision::Uncertain) => report.included += 1,
            Ok(ScreeningDecision::Exclude) => report.excluded += 1,
            Err(e) => {
                eprintln!("[screen fulltext] error on record {}: {}", record.id, e);
                report.errors += 1;
            }
        }
    }

    Ok(report)
}

async fn screen_fulltext_record(
    pool: &SqlitePool,
    review: &Review,
    record: &Record,
    provider: &dyn LlmProvider,
    query_emb: &[f32],
    top_k: usize,
    on_progress: &(dyn Fn(usize, usize, &str, &str) + Sync),
    index: usize,
    total: usize,
) -> Result<ScreeningDecision, ArchivistError> {
    let raw_chunks = archivist_storage::get_chunks_for_record(pool, record.id).await?;

    let chunks_with_emb: Vec<(String, Vec<f32>)> = raw_chunks
        .into_iter()
        .filter_map(|(content, emb_bytes)| {
            Some((content, bytes_to_embedding(&emb_bytes?)))
        })
        .collect();

    let context_chunks = if chunks_with_emb.is_empty() {
        vec![format!(
            "Title: {}\n\nAbstract: {}",
            record.title,
            record.abstract_text.as_deref().unwrap_or("Not available")
        )]
    } else {
        top_k_chunks(&chunks_with_emb, query_emb, top_k)
    };

    let prompt = archivist_rag::build_fulltext_prompt(review, &context_chunks);

    let req = ChatRequest {
        system: prompt,
        messages: vec![ChatMessage {
            role: Role::User,
            content: format!(
                "Article title: {}\nYear: {}",
                record.title,
                record.year.map(|y| y.to_string()).unwrap_or_else(|| "unknown".to_string())
            ),
        }],
        max_tokens: 256,
    };

    let resp = provider.complete(req).await?;
    let (decision, rationale) = parse_judgment(&resp.content);

    let new_state = match &decision {
        ScreeningDecision::Include | ScreeningDecision::Uncertain => ScreeningState::Included,
        ScreeningDecision::Exclude => ScreeningState::Excluded,
    };

    let label = match &decision {
        ScreeningDecision::Include   => "INCLUDE",
        ScreeningDecision::Exclude   => "EXCLUDE",
        ScreeningDecision::Uncertain => "UNCERTAIN→INCLUDE",
    };
    on_progress(index, total, &record.title, label);

    let event = ScreeningEvent {
        record_id: record.id,
        phase: ScreeningPhase::Fulltext,
        decision: decision.clone(),
        model: Some(provider.model_id().to_string()),
        rationale: Some(rationale),
    };
    archivist_storage::save_screening_event(pool, &event).await?;
    archivist_storage::update_record_state(pool, record.id, new_state.as_str()).await?;

    Ok(decision)
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use archivist_core::{
        traits::{ChatRequest, ChatResponse, LlmProvider},
        types::{NewReview, Record},
        ArchivistError,
    };
    use archivist_storage::{SqlitePool, create_review, get_records_by_state, save_records};
    use async_trait::async_trait;
    use chrono::Utc;
    use uuid::Uuid;

    // ── Helpers ───────────────────────────────────────────────────────────────

    async fn test_pool() -> SqlitePool {
        archivist_storage::connect_memory().await.unwrap()
    }

    fn new_review() -> NewReview {
        NewReview {
            title: "Test Review".to_string(),
            research_question: "Does ML improve diagnosis?".to_string(),
            inclusion_criteria: vec!["machine learning".to_string()],
            exclusion_criteria: vec!["before 2010".to_string()],
        }
    }

    fn make_record(review_id: Uuid, title: &str) -> Record {
        Record {
            id: Uuid::new_v4(),
            review_id,
            title: title.to_string(),
            authors: vec![],
            year: Some(2024),
            doi: None,
            abstract_text: Some("Abstract text about the topic.".to_string()),
            source: "test".to_string(),
            source_id: Uuid::new_v4().to_string(),
            screening_state: ScreeningState::Identified.as_str().to_string(),
            created_at: Utc::now(),
        }
    }

    // ── Mock providers ────────────────────────────────────────────────────────

    struct ConstProvider(&'static str);

    #[async_trait]
    impl LlmProvider for ConstProvider {
        fn model_id(&self) -> &str { "const-mock" }
        async fn complete(&self, _: ChatRequest) -> Result<ChatResponse, ArchivistError> {
            Ok(ChatResponse { content: self.0.to_string(), tokens_used: None })
        }
    }

    /// Returns responses in sequence; repeats the last one when exhausted.
    struct SeqProvider(std::sync::Mutex<std::collections::VecDeque<&'static str>>);

    impl SeqProvider {
        fn new(items: &[&'static str]) -> Self {
            Self(std::sync::Mutex::new(items.iter().copied().collect()))
        }
    }

    #[async_trait]
    impl LlmProvider for SeqProvider {
        fn model_id(&self) -> &str { "seq-mock" }
        async fn complete(&self, _: ChatRequest) -> Result<ChatResponse, ArchivistError> {
            // Lock scope ends before any await — safe to hold std::Mutex here.
            let r = {
                let mut q = self.0.lock().unwrap();
                let v = q.pop_front().unwrap_or(r#"{"decision":"uncertain","rationale":"default"}"#);
                v.to_string()
            };
            Ok(ChatResponse { content: r, tokens_used: None })
        }
    }

    // ── Tests ─────────────────────────────────────────────────────────────────

    #[tokio::test]
    async fn t1_include() {
        let pool = test_pool().await;
        let review = create_review(&pool, &new_review()).await.unwrap();
        save_records(&pool, &[make_record(review.id, "Deep learning for cancer detection")]).await.unwrap();

        let p = ConstProvider(r#"{"decision":"include","rationale":"Relevant"}"#);
        let report = screen_titles(&pool, &review, &p, |_, _, _, _| {}).await.unwrap();

        assert_eq!(report.total, 1);
        assert_eq!(report.included, 1);
        let rows = get_records_by_state(&pool, review.id, ScreeningState::TitleInclude.as_str()).await.unwrap();
        assert_eq!(rows.len(), 1);
    }

    #[tokio::test]
    async fn t1_exclude() {
        let pool = test_pool().await;
        let review = create_review(&pool, &new_review()).await.unwrap();
        save_records(&pool, &[make_record(review.id, "Roman architecture history")]).await.unwrap();

        let p = ConstProvider(r#"{"decision":"exclude","rationale":"Off-topic"}"#);
        let report = screen_titles(&pool, &review, &p, |_, _, _, _| {}).await.unwrap();

        assert_eq!(report.excluded, 1);
    }

    #[test]
    fn json_fence_stripped() {
        let (dec, rat) = parse_judgment("```json\n{\"decision\":\"uncertain\",\"rationale\":\"ambiguous\"}\n```");
        assert!(matches!(dec, ScreeningDecision::Uncertain));
        assert_eq!(rat, "ambiguous");
    }

    #[tokio::test]
    async fn full_t1_to_t2_pipeline() {
        let pool = test_pool().await;
        let review = create_review(&pool, &new_review()).await.unwrap();
        save_records(&pool, &[
            make_record(review.id, "ML for retinopathy detection"),
            make_record(review.id, "Cooking recipes for diabetics"),
        ]).await.unwrap();

        // T1: first → include, second → uncertain
        let p1 = SeqProvider::new(&[
            r#"{"decision":"include","rationale":"Relevant"}"#,
            r#"{"decision":"uncertain","rationale":"Needs abstract"}"#,
        ]);
        let r1 = screen_titles(&pool, &review, &p1, |_, _, _, _| {}).await.unwrap();
        assert_eq!(r1.included, 1);
        assert_eq!(r1.uncertain, 1);

        // T2: both TitleInclude + TitleUncertain → both get included by abstract
        let p2 = ConstProvider(r#"{"decision":"include","rationale":"Abstract confirms"}"#);
        let r2 = screen_abstracts(&pool, &review, &p2, |_, _, _, _| {}).await.unwrap();
        assert_eq!(r2.total, 2);
        assert_eq!(r2.included, 2);
    }
}

/// T2 — screen `TitleInclude` and `TitleUncertain` records by abstract.
pub async fn screen_abstracts(
    pool: &SqlitePool,
    review: &Review,
    provider: &dyn LlmProvider,
    on_progress: impl Fn(usize, usize, &str, &str) + Send + Sync,
) -> Result<ScreeningReport, ArchivistError> {
    let records = archivist_storage::get_records_by_states(
        pool,
        review.id,
        &[
            ScreeningState::TitleInclude.as_str(),
            ScreeningState::TitleUncertain.as_str(),
        ],
    )
    .await?;

    let mut report = ScreeningReport { total: records.len(), ..Default::default() };

    for (i, record) in records.iter().enumerate() {
        match screen_record(pool, review, record, provider, ScreeningPhase::Abstract, &on_progress, i + 1, report.total).await {
            Ok(ScreeningDecision::Include)   => report.included += 1,
            Ok(ScreeningDecision::Exclude)   => report.excluded += 1,
            Ok(ScreeningDecision::Uncertain) => report.uncertain += 1,
            Err(e) => {
                eprintln!("[screen] error on record {}: {}", record.id, e);
                report.errors += 1;
            }
        }
    }

    Ok(report)
}
