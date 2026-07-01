use serde::Deserialize;

use super::{PaperRecord, PaperSource};

/// Legacy combined web source (Serper → Tavily). Prefer `brave`, `duckduckgo`, `scholar_web`.
pub struct WebSearchSource {
    serper_key: Option<String>,
    tavily_key: Option<String>,
}

impl WebSearchSource {
    pub fn new(serper_key: Option<String>, tavily_key: Option<String>) -> Self {
        Self {
            serper_key,
            tavily_key,
        }
    }

    pub fn is_available(&self) -> bool {
        self.serper_key.is_some() || self.tavily_key.is_some()
    }
}

#[derive(Deserialize)]
struct SerperResponse {
    organic: Option<Vec<SerperResult>>,
}

#[derive(Deserialize)]
struct SerperResult {
    title: Option<String>,
    link: Option<String>,
    snippet: Option<String>,
}

pub async fn search_serper_query(
    query: &str,
    n: usize,
    key: &str,
) -> anyhow::Result<Vec<PaperRecord>> {
    let client = reqwest::Client::new();
    let body = serde_json::json!({
        "q": query,
        "num": n.min(100),
    });
    let resp: SerperResponse = client
        .post("https://google.serper.dev/search")
        .header("X-API-KEY", key)
        .json(&body)
        .send()
        .await?
        .json()
        .await?;

    Ok(resp
        .organic
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .filter_map(|(i, r)| serper_hit_to_record(i, r))
        .collect())
}

fn serper_hit_to_record(i: usize, r: SerperResult) -> Option<PaperRecord> {
    let title = r.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let link = r.link?;
    Some(PaperRecord {
        source: "serper".into(),
        source_id: format!("serper:{i}"),
        title,
        authors: vec![],
        year: None,
        abstract_text: r.snippet,
        doi: extract_doi_from_url(&link),
        citations: None,
        oa_url: Some(link),
    })
}

#[derive(Deserialize)]
struct TavilyResponse {
    results: Vec<TavilyResult>,
}

#[derive(Deserialize)]
struct TavilyResult {
    title: Option<String>,
    url: Option<String>,
    content: Option<String>,
}

pub async fn search_tavily_query(
    query: &str,
    n: usize,
    key: &str,
) -> anyhow::Result<Vec<PaperRecord>> {
    let client = reqwest::Client::new();
    let body = serde_json::json!({
        "api_key": key,
        "query": query,
        "max_results": n.min(20),
        "search_depth": "basic",
    });
    let resp: TavilyResponse = client
        .post("https://api.tavily.com/search")
        .json(&body)
        .send()
        .await?
        .json()
        .await?;

    Ok(resp
        .results
        .into_iter()
        .enumerate()
        .filter_map(|(i, r)| tavily_hit_to_record(i, r))
        .collect())
}

fn tavily_hit_to_record(i: usize, r: TavilyResult) -> Option<PaperRecord> {
    let title = r.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let url = r.url?;
    Some(PaperRecord {
        source: "tavily".into(),
        source_id: format!("tavily:{i}"),
        title,
        authors: vec![],
        year: None,
        abstract_text: r.content,
        doi: extract_doi_from_url(&url),
        citations: None,
        oa_url: Some(url),
    })
}

/// Pull DOI from common URL patterns (doi.org, publisher links).
pub fn extract_doi_from_url(url: &str) -> Option<String> {
    let lower = url.to_lowercase();
    if let Some(pos) = lower.find("doi.org/") {
        let rest = &url[pos + 8..];
        let doi: String = rest
            .chars()
            .take_while(|c| !matches!(c, '?' | '#' | '&' | ' '))
            .collect();
        if !doi.is_empty() {
            return Some(doi);
        }
    }
    None
}

#[async_trait::async_trait]
impl PaperSource for WebSearchSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        if let Some(key) = &self.serper_key {
            return search_serper_query(&format!("{query} research paper"), max_results, key).await;
        }
        if let Some(key) = &self.tavily_key {
            return search_tavily_query(&format!("{query} academic paper"), max_results, key).await;
        }
        anyhow::bail!("no web search API key configured (set web.serper_key or web.tavily_key)");
    }

    fn name(&self) -> &str {
        "web"
    }
}
