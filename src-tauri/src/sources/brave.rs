use serde::Deserialize;

use super::credentials::SourceCredentials;
use super::http_util::{get_with_retry, throttle};
use super::{PaperRecord, PaperSource};
use std::time::Duration;

pub struct BraveSearchSource {
    api_key: String,
    client: reqwest::Client,
}

impl BraveSearchSource {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }

    pub fn from_credentials(creds: &SourceCredentials) -> Option<Self> {
        creds
            .brave_api_key
            .clone()
            .filter(|k| !k.is_empty())
            .map(Self::new)
    }

    pub async fn search_query(
        &self,
        query: &str,
        max_results: usize,
    ) -> anyhow::Result<Vec<PaperRecord>> {
        let mut collected = Vec::new();
        let mut offset = 0u32;
        let page = 20usize;
        let mut last_req = None;
        let interval = Duration::from_millis(1100);

        while collected.len() < max_results {
            throttle(interval, &mut last_req).await;

            let count = (max_results - collected.len()).min(page);
            let url = format!(
                "https://api.search.brave.com/res/v1/web/search?q={}&count={count}&offset={offset}",
                urlencoding::encode(query),
            );

            let resp = get_with_retry(
                &self.client,
                &url,
                &[("X-Subscription-Token", self.api_key.as_str())],
            )
            .await?;
            let body = resp.text().await?;
            let parsed: BraveResponse = serde_json::from_str(&body).map_err(|e| {
                anyhow::anyhow!("Brave parse error: {e}; body: {}", &body[..body.len().min(200)])
            })?;

            let batch: Vec<PaperRecord> = parsed
                .web
                .and_then(|w| w.results)
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .filter_map(|(i, r)| hit_to_record("brave", offset as usize + i, &r))
                .collect();

            if batch.is_empty() {
                break;
            }

            let n = batch.len();
            collected.extend(batch);
            offset += n as u32;

            if n < count {
                break;
            }
        }

        collected.truncate(max_results);
        Ok(collected)
    }
}

#[derive(Deserialize)]
struct BraveResponse {
    web: Option<BraveWeb>,
}

#[derive(Deserialize)]
struct BraveWeb {
    results: Option<Vec<BraveHit>>,
}

#[derive(Deserialize)]
struct BraveHit {
    title: Option<String>,
    url: Option<String>,
    description: Option<String>,
}

fn hit_to_record(source: &str, idx: usize, r: &BraveHit) -> Option<PaperRecord> {
    let title = r.title.as_deref()?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let link = r.url.as_deref()?;
    let doi = super::web::extract_doi_from_url(link);
    Some(PaperRecord {
        source: source.into(),
        source_id: format!("{source}:{idx}"),
        title,
        authors: vec![],
        year: None,
        abstract_text: r.description.clone(),
        doi,
        citations: None,
        oa_url: Some(link.to_string()),
    })
}

#[async_trait::async_trait]
impl PaperSource for BraveSearchSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        self.search_query(query, max_results).await
    }

    fn name(&self) -> &str {
        "brave"
    }
}
