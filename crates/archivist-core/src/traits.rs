use async_trait::async_trait;

use crate::{
    error::ArchivistError,
    types::{Query, Record},
};

/// A literature source (OpenAlex, PubMed, Crossref, …).
/// Implement this trait to add a new connector without touching the pipeline.
#[async_trait]
pub trait Source: Send + Sync {
    fn name(&self) -> &str;
    async fn search(&self, query: &Query) -> Result<Vec<Record>, ArchivistError>;
}

/// An LLM provider (Ollama, OpenAI-compatible, Anthropic, …).
/// The pipeline selects a provider per tier (T1/T2/T3).
#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn model_id(&self) -> &str;
    async fn complete(&self, req: ChatRequest) -> Result<ChatResponse, ArchivistError>;
}

/// An embedding provider (Ollama /api/embeddings, OpenAI /v1/embeddings, …).
#[async_trait]
pub trait Embedder: Send + Sync {
    fn model_id(&self) -> &str;
    async fn embed(&self, text: &str) -> Result<Vec<f32>, ArchivistError>;
}

#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub system: String,
    pub messages: Vec<ChatMessage>,
    pub max_tokens: u32,
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone)]
pub struct ChatResponse {
    pub content: String,
    pub tokens_used: Option<u32>,
}
