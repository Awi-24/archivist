use anyhow::Result;
use serde::Deserialize;

pub async fn list_models(
    provider: &str,
    base_url: Option<&str>,
    api_key: Option<&str>,
    embed_only: bool,
) -> Result<Vec<String>> {
    match provider {
        "ollama" => list_ollama(base_url, embed_only).await,
        "lmstudio" | "openai" | "openai_compat" => {
            list_openai_compat(base_url, api_key, embed_only).await
        }
        "anthropic" => Ok(vec![]),
        other => anyhow::bail!("unknown provider: {other}"),
    }
}

async fn list_ollama(base_url: Option<&str>, embed_only: bool) -> Result<Vec<String>> {
    let base = base_url.unwrap_or("http://localhost:11434");
    let url = format!("{}/api/tags", base.trim_end_matches('/'));
    let client = reqwest::Client::new();
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Ollama models {body}");
    }

    #[derive(Deserialize)]
    struct TagsResponse {
        models: Vec<OllamaModel>,
    }
    #[derive(Deserialize)]
    struct OllamaModel {
        name: String,
    }

    let parsed: TagsResponse = resp.json().await?;
    let mut names: Vec<String> = parsed.models.into_iter().map(|m| m.name).collect();
    if embed_only {
        names.retain(|n| n.to_lowercase().contains("embed"));
    }
    names.sort();
    names.dedup();
    Ok(names)
}

async fn list_openai_compat(
    base_url: Option<&str>,
    api_key: Option<&str>,
    embed_only: bool,
) -> Result<Vec<String>> {
    let base = base_url.unwrap_or("http://localhost:1234/v1");
    let url = format!("{}/models", base.trim_end_matches('/'));
    let client = reqwest::Client::new();
    let mut req = client.get(&url);
    if let Some(key) = api_key.filter(|k| !k.is_empty()) {
        req = req.bearer_auth(key);
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("models API {body}");
    }

    #[derive(Deserialize)]
    struct ModelsResponse {
        data: Vec<OpenAiModel>,
    }
    #[derive(Deserialize)]
    struct OpenAiModel {
        id: String,
    }

    let parsed: ModelsResponse = resp.json().await?;
    let mut ids: Vec<String> = parsed.data.into_iter().map(|m| m.id).collect();
    if embed_only {
        ids.retain(|id| {
            let l = id.to_lowercase();
            l.contains("embed") || l.contains("nomic") || l.contains("bge")
        });
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}
