use super::http_util::{throttle, USER_AGENT};
use super::{PaperRecord, PaperSource};
use std::time::Duration;

/// DuckDuckGo HTML Lite search (no API key). Unofficial HTML interface — may be rate-limited.
pub struct DuckDuckGoSource {
    client: reqwest::Client,
}

impl Default for DuckDuckGoSource {
    fn default() -> Self {
        Self::new()
    }
}

impl DuckDuckGoSource {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    pub async fn search_query(
        &self,
        query: &str,
        max_results: usize,
    ) -> anyhow::Result<Vec<PaperRecord>> {
        let mut last_req = None;
        throttle(Duration::from_millis(2000), &mut last_req).await;

        let body = format!("q={}", urlencoding::encode(query));
        let resp = self
            .client
            .post("https://html.duckduckgo.com/html/")
            .header("User-Agent", USER_AGENT)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await?;

        if !resp.status().is_success() {
            anyhow::bail!("DuckDuckGo HTTP {}", resp.status());
        }

        let html = resp.text().await?;
        Ok(parse_ddg_html(&html, max_results))
    }
}

fn parse_ddg_html(html: &str, max_results: usize) -> Vec<PaperRecord> {
    let mut records = Vec::new();
    let lower = html.to_lowercase();
    let mut search_from = 0usize;

    while records.len() < max_results {
        let Some(title_pos) = lower[search_from..].find("result__a") else {
            break;
        };
        let abs_pos = search_from + title_pos;
        let chunk = &html[abs_pos..abs_pos.min(html.len()).saturating_add(800)];

        let Some((title, url)) = parse_result_link(chunk) else {
            search_from = abs_pos + 8;
            continue;
        };

        let snippet = parse_snippet_near(html, abs_pos);
        let doi = super::web::extract_doi_from_url(&url);
        let idx = records.len();

        records.push(PaperRecord {
            source: "duckduckgo".into(),
            source_id: format!("ddg:{idx}"),
            title,
            authors: vec![],
            year: None,
            abstract_text: snippet,
            doi,
            citations: None,
            oa_url: Some(url),
        });

        search_from = abs_pos + 8;
    }

    records
}

fn parse_result_link(chunk: &str) -> Option<(String, String)> {
    let href_start = chunk.find("href=\"")? + 6;
    let href_rest = &chunk[href_start..];
    let href_end = href_rest.find('"')?;
    let mut url = href_rest[..href_end].to_string();
    if url.starts_with("//") {
        url = format!("https:{url}");
    }
    let gt = chunk.find('>')?;
    let lt = chunk[gt + 1..].find('<')?;
    let title = chunk[gt + 1..gt + 1 + lt].trim().to_string();
    if title.is_empty() || url.is_empty() {
        return None;
    }
    Some((title, url))
}

fn parse_snippet_near(html: &str, pos: usize) -> Option<String> {
    let slice = &html[pos..pos.min(html.len()).saturating_add(1200)];
    let lower = slice.to_lowercase();
    let sp = lower.find("result__snippet")?;
    let chunk = &slice[sp..];
    let gt = chunk.find('>')?;
    let lt = chunk[gt + 1..].find('<')?;
    let text = chunk[gt + 1..gt + 1 + lt].trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

#[async_trait::async_trait]
impl PaperSource for DuckDuckGoSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        self.search_query(query, max_results).await
    }

    fn name(&self) -> &str {
        "duckduckgo"
    }
}
