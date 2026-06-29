#![allow(dead_code)]

use archivist_core::{
    traits::{ChatRequest, ChatResponse, LlmProvider, Role},
    ArchivistError,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

// ── Ollama ───────────────────────────────────────────────────────────────────

pub struct OllamaProvider {
    client: reqwest::Client,
    base_url: String,
    model: String,
}

impl OllamaProvider {
    pub fn new(base_url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            client: reqwest::Client::builder()
                // Ollama can be slow on first token for large models
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .unwrap(),
            base_url: base_url.into(),
            model: model.into(),
        }
    }

    pub fn local(model: impl Into<String>) -> Self {
        Self::new("http://localhost:11434", model)
    }
}

// ── Ollama API types ──────────────────────────────────────────────────────────

#[derive(Serialize)]
struct OllamaRequest {
    model: String,
    messages: Vec<OllamaMessage>,
    stream: bool,
    /// "json" forces Ollama to output bare JSON — no markdown fences, no preamble.
    format: String,
}

#[derive(Serialize)]
struct OllamaMessage {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct OllamaResponse {
    message: OllamaResponseMessage,
    #[allow(dead_code)]
    done: bool,
    prompt_eval_count: Option<u32>,
    eval_count: Option<u32>,
}

#[derive(Deserialize)]
struct OllamaResponseMessage {
    content: String,
}

#[async_trait]
impl LlmProvider for OllamaProvider {
    fn model_id(&self) -> &str {
        &self.model
    }

    async fn complete(&self, req: ChatRequest) -> Result<ChatResponse, ArchivistError> {
        let mut messages: Vec<OllamaMessage> = Vec::new();

        if !req.system.is_empty() {
            messages.push(OllamaMessage { role: "system", content: req.system });
        }

        for msg in req.messages {
            messages.push(OllamaMessage {
                role: match msg.role {
                    Role::User      => "user",
                    Role::Assistant => "assistant",
                },
                content: msg.content,
            });
        }

        let body = OllamaRequest {
            model: self.model.clone(),
            messages,
            stream: false,
            format: "json".to_string(),
        };

        let url = format!("{}/api/chat", self.base_url);
        let resp = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| ArchivistError::Llm(format!("ollama request failed: {}", e)))?;

        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(ArchivistError::Llm(format!(
                "ollama HTTP {}: {}",
                status, text
            )));
        }

        let oa: OllamaResponse = resp
            .json()
            .await
            .map_err(|e| ArchivistError::Llm(format!("ollama parse error: {}", e)))?;

        let tokens_used = oa
            .prompt_eval_count
            .and_then(|p| oa.eval_count.map(|e| p + e));

        Ok(ChatResponse {
            content: oa.message.content,
            tokens_used,
        })
    }
}

// ── OpenAI-compatible (LMStudio, OpenAI, etc.) ───────────────────────────────

pub struct OpenAiCompatProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
    /// When true, sends `response_format: json_schema` for structured screening output.
    /// Set to false for free-text chat completions.
    structured: bool,
}

impl OpenAiCompatProvider {
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .unwrap(),
            base_url: base_url.into(),
            api_key: api_key.into(),
            model: model.into(),
            structured: true,
        }
    }

    /// Creates a provider for plain-text completions (no JSON schema constraint).
    pub fn new_plain(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self { structured: false, ..Self::new(base_url, api_key, model) }
    }

    pub fn lmstudio(model: impl Into<String>) -> Self {
        Self::new("http://localhost:1234", "", model)
    }
}

// ── OpenAI-compatible API types ───────────────────────────────────────────────

#[derive(Serialize)]
struct OaiRequest<'a> {
    model: &'a str,
    messages: Vec<OaiMessage>,
    max_tokens: u32,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<OaiResponseFormat>,
}

// Forces structured JSON output via LM Studio / OpenAI structured outputs.
// Uses json_schema (not json_object — LM Studio doesn't support that variant).
#[derive(Serialize)]
struct OaiResponseFormat {
    #[serde(rename = "type")]
    format_type: &'static str,
    json_schema: OaiJsonSchema,
}

#[derive(Serialize)]
struct OaiJsonSchema {
    name: &'static str,
    strict: bool,
    schema: OaiSchema,
}

#[derive(Serialize)]
struct OaiSchema {
    #[serde(rename = "type")]
    schema_type: &'static str,
    properties: serde_json::Value,
    required: &'static [&'static str],
    #[serde(rename = "additionalProperties")]
    additional_properties: bool,
}

fn screening_response_format() -> OaiResponseFormat {
    OaiResponseFormat {
        format_type: "json_schema",
        json_schema: OaiJsonSchema {
            name: "screening_decision",
            strict: true,
            schema: OaiSchema {
                schema_type: "object",
                properties: serde_json::json!({
                    "decision": {"type": "string", "enum": ["include", "exclude", "uncertain"]},
                    "rationale": {"type": "string"}
                }),
                required: &["decision", "rationale"],
                additional_properties: false,
            },
        },
    }
}

#[derive(Serialize)]
struct OaiMessage {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct OaiResponse {
    choices: Vec<OaiChoice>,
    usage: Option<OaiUsage>,
}

#[derive(Deserialize)]
struct OaiChoice {
    message: OaiResponseMessage,
}

#[derive(Deserialize)]
struct OaiResponseMessage {
    content: String,
}

#[derive(Deserialize)]
struct OaiUsage {
    total_tokens: Option<u32>,
}

#[async_trait]
impl LlmProvider for OpenAiCompatProvider {
    fn model_id(&self) -> &str {
        &self.model
    }

    async fn complete(&self, req: ChatRequest) -> Result<ChatResponse, ArchivistError> {
        let mut messages: Vec<OaiMessage> = Vec::new();

        if !req.system.is_empty() {
            messages.push(OaiMessage { role: "system", content: req.system });
        }
        for msg in req.messages {
            messages.push(OaiMessage {
                role: match msg.role {
                    Role::User      => "user",
                    Role::Assistant => "assistant",
                },
                content: msg.content,
            });
        }

        let body = OaiRequest {
            model: &self.model,
            messages,
            max_tokens: req.max_tokens,
            stream: false,
            response_format: if self.structured { Some(screening_response_format()) } else { None },
        };

        let url = format!("{}/v1/chat/completions", self.base_url);
        let mut builder = self.client.post(&url).json(&body);
        if !self.api_key.is_empty() {
            builder = builder.bearer_auth(&self.api_key);
        }

        let resp = builder
            .send()
            .await
            .map_err(|e| ArchivistError::Llm(format!("openai-compat request: {}", e)))?;

        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(ArchivistError::Llm(format!("openai-compat HTTP {}: {}", status, text)));
        }

        let oai: OaiResponse = resp
            .json()
            .await
            .map_err(|e| ArchivistError::Llm(format!("openai-compat parse: {}", e)))?;

        let content = oai
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .unwrap_or_default();

        let tokens_used = oai.usage.and_then(|u| u.total_tokens);

        Ok(ChatResponse { content, tokens_used })
    }
}
