use archivist_core::{ArchivistError, Embedder};
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub struct OllamaEmbedder {
    client: Client,
    base_url: String,
    pub model: String,
}

#[derive(Serialize)]
struct EmbedRequest<'a> {
    model: &'a str,
    prompt: &'a str,
}

#[derive(Deserialize)]
struct EmbedResponse {
    embedding: Vec<f32>,
}

impl OllamaEmbedder {
    pub fn new(base_url: impl Into<String>, model: impl Into<String>) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .expect("HTTP client init");
        Self { client, base_url: base_url.into(), model: model.into() }
    }

    pub fn local(model: impl Into<String>) -> Self {
        Self::new("http://localhost:11434", model)
    }

    pub async fn embed_text(&self, text: &str) -> Result<Vec<f32>, ArchivistError> {
        let resp: EmbedResponse = self
            .client
            .post(format!("{}/api/embeddings", self.base_url))
            .json(&EmbedRequest { model: &self.model, prompt: text })
            .send()
            .await
            .map_err(|e| ArchivistError::Http(e.to_string()))?
            .json()
            .await
            .map_err(|e| ArchivistError::Http(format!("embed parse: {}", e)))?;
        Ok(resp.embedding)
    }
}

#[async_trait]
impl Embedder for OllamaEmbedder {
    fn model_id(&self) -> &str { &self.model }
    async fn embed(&self, text: &str) -> Result<Vec<f32>, ArchivistError> {
        self.embed_text(text).await
    }
}

// ── OpenAI-compatible embedder (LM Studio, OpenAI) ───────────────────────────

pub struct OpenAiCompatEmbedder {
    client: Client,
    base_url: String,
    pub model: String,
}

#[derive(Serialize)]
struct OaiEmbedRequest<'a> {
    model: &'a str,
    input: &'a str,
}

#[derive(Deserialize)]
struct OaiEmbedResponse {
    data: Vec<OaiEmbedData>,
}

#[derive(Deserialize)]
struct OaiEmbedData {
    embedding: Vec<f32>,
}

impl OpenAiCompatEmbedder {
    pub fn new(base_url: impl Into<String>, model: impl Into<String>) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .expect("HTTP client init");
        Self { client, base_url: base_url.into(), model: model.into() }
    }

    pub fn lmstudio(model: impl Into<String>) -> Self {
        Self::new("http://localhost:1234", model)
    }

    pub async fn embed_text(&self, text: &str) -> Result<Vec<f32>, ArchivistError> {
        let resp: OaiEmbedResponse = self
            .client
            .post(format!("{}/v1/embeddings", self.base_url))
            .json(&OaiEmbedRequest { model: &self.model, input: text })
            .send()
            .await
            .map_err(|e| ArchivistError::Http(e.to_string()))?
            .json()
            .await
            .map_err(|e| ArchivistError::Http(format!("oai-embed parse: {}", e)))?;

        resp.data
            .into_iter()
            .next()
            .map(|d| d.embedding)
            .ok_or_else(|| ArchivistError::Http("empty embedding response".to_string()))
    }
}

#[async_trait]
impl Embedder for OpenAiCompatEmbedder {
    fn model_id(&self) -> &str { &self.model }
    async fn embed(&self, text: &str) -> Result<Vec<f32>, ArchivistError> {
        self.embed_text(text).await
    }
}

// ── Serialization helpers ─────────────────────────────────────────────────────

pub fn embedding_to_bytes(emb: &[f32]) -> Vec<u8> {
    emb.iter().flat_map(|f| f.to_le_bytes()).collect()
}

pub fn bytes_to_embedding(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}
