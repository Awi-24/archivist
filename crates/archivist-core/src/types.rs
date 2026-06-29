use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Review {
    pub id: Uuid,
    pub title: String,
    pub research_question: String,
    pub inclusion_criteria: Vec<String>,
    pub exclusion_criteria: Vec<String>,
    pub created_at: DateTime<Utc>,
}

/// Input type for creating a new Review (id and created_at are generated).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewReview {
    pub title: String,
    pub research_question: String,
    pub inclusion_criteria: Vec<String>,
    pub exclusion_criteria: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Query {
    pub id: Uuid,
    pub review_id: Uuid,
    pub source: String,
    pub expression: String,
    pub executed_at: Option<DateTime<Utc>>,
    pub result_count: Option<i64>,
}

/// A normalized record from any source.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: Uuid,
    pub review_id: Uuid,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub doi: Option<String>,
    pub abstract_text: Option<String>,
    pub source: String,
    pub source_id: String,
    pub screening_state: String,
    pub created_at: DateTime<Utc>,
}
