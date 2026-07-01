use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Review {
    pub id: String,
    pub name: String,
    pub project_dir: String,
    pub research_q: Option<String>,
    pub protocol: Option<String>,
    pub phase: String,
    pub parent_review_id: Option<String>,
    pub focus_note: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Message {
    pub id: String,
    pub review_id: String,
    pub role: String,
    pub turn_index: i64,
    pub blocks: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Paper {
    pub id: String,
    pub review_id: String,
    pub source: String,
    pub source_id: String,
    pub title: String,
    pub authors: String,
    pub year: Option<i64>,
    #[sqlx(rename = "abstract")]
    pub abstract_text: Option<String>,
    pub doi: Option<String>,
    pub citations: Option<i64>,
    pub oa_url: Option<String>,
    pub pdf_path: Option<String>,
    pub screening_state: String,
    pub exclusion_phase: Option<String>,
    pub exclusion_reason: Option<String>,
    pub model_used: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Checkpoint {
    pub id: String,
    pub review_id: String,
    pub message_id: Option<String>,
    pub label: String,
    pub paper_counts: String,
    pub state_snapshot: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[allow(dead_code)]
pub struct ScreeningEvent {
    pub id: String,
    pub paper_id: String,
    pub phase: String,
    pub decision: String,
    pub model: Option<String>,
    pub rationale: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct PdfChunk {
    pub id: String,
    pub paper_id: String,
    pub chunk_idx: i64,
    pub text: String,
    pub embedding: Option<Vec<u8>>,
    pub parent_idx: i64,
    pub parent_text: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NewPaper {
    pub review_id: String,
    pub source: String,
    pub source_id: String,
    pub title: String,
    pub authors: String,
    pub year: Option<i64>,
    pub abstract_text: Option<String>,
    pub doi: Option<String>,
    pub citations: Option<i64>,
    pub oa_url: Option<String>,
}
