use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::storage::{queries, DbPool};

use super::{
    anthropic::AnthropicProvider, ollama::OllamaProvider, openai::OpenAiProvider, LlmProvider,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub tier: String,
    pub name: String,
    pub model: String,
    pub base_url: Option<String>,
}

pub struct ProviderRegistry {
    db: DbPool,
}

impl ProviderRegistry {
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }

    pub async fn for_tier(&self, tier: &str) -> Result<Box<dyn LlmProvider>> {
        let name = queries::get_setting(&self.db, &format!("provider.{tier}.name"))
            .await?
            .unwrap_or_else(|| "ollama".to_string());
        let model = queries::get_setting(&self.db, &format!("provider.{tier}.model"))
            .await?
            .unwrap_or_else(|| default_model(&name, tier));
        let base_url =
            queries::get_setting(&self.db, &format!("provider.{tier}.base_url")).await?;
        let api_key = queries::get_setting(&self.db, &format!("provider.{tier}.api_key"))
            .await?
            .unwrap_or_default();

        Ok(match name.as_str() {
            "ollama" => Box::new(OllamaProvider::new(
                model,
                base_url.unwrap_or_else(|| "http://localhost:11434".to_string()),
            )),
            "lmstudio" => Box::new(OpenAiProvider::new(
                model,
                base_url.unwrap_or_else(|| "http://localhost:1234/v1".to_string()),
                api_key,
            )),
            "openai" => Box::new(OpenAiProvider::new(
                model,
                base_url.unwrap_or_else(|| "https://api.openai.com/v1".to_string()),
                api_key,
            )),
            "anthropic" => Box::new(AnthropicProvider::new(model, api_key)),
            other => anyhow::bail!("unknown provider: {other}"),
        })
    }

    pub async fn list(&self) -> Result<Vec<ProviderInfo>> {
        let mut infos = Vec::new();
        for tier in ["t2", "t3", "t4"] {
            let name = queries::get_setting(&self.db, &format!("provider.{tier}.name"))
                .await?
                .unwrap_or_else(|| "ollama".to_string());
            let model = queries::get_setting(&self.db, &format!("provider.{tier}.model"))
                .await?
                .unwrap_or_else(|| default_model(&name, tier));
            let base_url =
                queries::get_setting(&self.db, &format!("provider.{tier}.base_url")).await?;
            infos.push(ProviderInfo { tier: tier.to_string(), name, model, base_url });
        }
        Ok(infos)
    }
}

fn default_model(provider: &str, tier: &str) -> String {
    match (provider, tier) {
        ("ollama", "t2") => "llama3.2:3b",
        ("ollama", "t3") => "llama3.1:8b",
        ("ollama", "t4") => "qwen2.5:14b",
        ("lmstudio", _) => "local-model",
        ("anthropic", "t2") => "claude-haiku-4-5-20251001",
        ("anthropic", "t3") | ("anthropic", "t4") => "claude-sonnet-4-6",
        ("openai", "t2") => "gpt-4o-mini",
        ("openai", _) => "gpt-4o",
        _ => "default",
    }
    .to_string()
}
