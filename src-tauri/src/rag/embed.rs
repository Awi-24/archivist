use anyhow::Result;
use serde::Deserialize;

use crate::storage::{queries, DbPool};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbedBackend {
    Ollama,
    OpenAiCompat,
}

pub struct EmbedClient {
    backend: EmbedBackend,
    pub base_url: String,
    pub model: String,
    client: reqwest::Client,
}

impl EmbedClient {
    pub fn new_ollama(base_url: String, model: String) -> Self {
        Self {
            backend: EmbedBackend::Ollama,
            base_url,
            model,
            client: reqwest::Client::new(),
        }
    }

    pub fn new_openai_compat(base_url: String, model: String) -> Self {
        Self {
            backend: EmbedBackend::OpenAiCompat,
            base_url,
            model,
            client: reqwest::Client::new(),
        }
    }

    /// Load embed client from SQLite settings.
    /// Keys: `rag.embed_provider` (ollama|lmstudio), `rag.embed_base_url`, `rag.embed_model`
    pub async fn from_db(db: &DbPool) -> Result<Self> {
        let provider = queries::get_setting(db, "rag.embed_provider")
            .await?
            .unwrap_or_else(|| "lmstudio".to_string());
        let base_url = queries::get_setting(db, "rag.embed_base_url").await?;
        let model = queries::get_setting(db, "rag.embed_model")
            .await?
            .unwrap_or_else(|| "text-embedding-nomic-embed-text-v1.5".to_string());

        Ok(match provider.as_str() {
            "ollama" => Self::new_ollama(
                base_url.unwrap_or_else(|| "http://localhost:11434".to_string()),
                model,
            ),
            "lmstudio" | "openai" | "openai_compat" => Self::new_openai_compat(
                base_url.unwrap_or_else(|| "http://localhost:1234/v1".to_string()),
                model,
            ),
            other => anyhow::bail!("unknown embed provider: {other}"),
        })
    }

    pub async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        match self.backend {
            EmbedBackend::Ollama => self.embed_ollama(text).await,
            EmbedBackend::OpenAiCompat => self.embed_openai(text).await,
        }
    }

    async fn embed_ollama(&self, text: &str) -> Result<Vec<f32>> {
        let url = format!("{}/api/embeddings", self.base_url.trim_end_matches('/'));
        let resp = self
            .client
            .post(&url)
            .json(&serde_json::json!({
                "model": self.model,
                "prompt": text
            }))
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("Ollama embeddings {status}: {body}");
        }

        #[derive(Deserialize)]
        struct EmbedResp {
            embedding: Vec<f32>,
        }
        let parsed: EmbedResp = resp.json().await?;
        Ok(parsed.embedding)
    }

    async fn embed_openai(&self, text: &str) -> Result<Vec<f32>> {
        let url = format!("{}/embeddings", self.base_url.trim_end_matches('/'));
        let resp = self
            .client
            .post(&url)
            .json(&serde_json::json!({
                "model": self.model,
                "input": text
            }))
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("OpenAI/LM Studio embeddings {status}: {body}");
        }

        #[derive(Deserialize)]
        struct OpenAiResp {
            data: Vec<OpenAiItem>,
        }
        #[derive(Deserialize)]
        struct OpenAiItem {
            embedding: Vec<f32>,
        }

        let parsed: OpenAiResp = resp.json().await?;
        parsed
            .data
            .into_iter()
            .next()
            .map(|d| d.embedding)
            .ok_or_else(|| anyhow::anyhow!("empty embedding response"))
    }
}

/// Encode a float vector to little-endian bytes for BLOB storage.
pub fn encode(embedding: &[f32]) -> Vec<u8> {
    embedding.iter().flat_map(|f| f.to_le_bytes()).collect()
}

/// Decode little-endian bytes back to a float vector.
pub fn decode(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}
