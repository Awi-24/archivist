use serde::Deserialize;

use super::credentials::SourceCredentials;
use super::http_util::{get_with_retry, throttle};
use super::{PaperRecord, PaperSource};
use std::time::Duration;

pub struct SemanticScholarSource {
    api_key: Option<String>,
    client: reqwest::Client,
}

impl SemanticScholarSource {
    pub fn from_credentials(creds: &SourceCredentials) -> Self {
        Self {
            api_key: creds.semantic_scholar_api_key.clone(),
            client: reqwest::Client::new(),
        }
    }

    fn headers(&self) -> Vec<(&'static str, String)> {
        let mut h = vec![];
        if let Some(key) = &self.api_key {
            h.push(("x-api-key", key.clone()));
        }
        h
    }
}

#[derive(Deserialize)]
struct Response {
    data: Vec<Paper>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Paper {
    paper_id: String,
    title: Option<String>,
    authors: Option<Vec<SAuthor>>,
    year: Option<i64>,
    #[serde(rename = "abstract")]
    abstract_text: Option<String>,
    external_ids: Option<ExternalIds>,
    citation_count: Option<i64>,
    open_access_pdf: Option<OpenAccessPdf>,
}

#[derive(Deserialize)]
struct SAuthor {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
struct ExternalIds {
    #[serde(rename = "DOI")]
    doi: Option<String>,
    #[serde(rename = "ArXiv")]
    arxiv: Option<String>,
}

#[derive(Deserialize)]
struct OpenAccessPdf {
    url: Option<String>,
}

fn paper_to_record(p: Paper) -> Option<PaperRecord> {
    let title = p.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let authors = p
        .authors
        .unwrap_or_default()
        .into_iter()
        .map(|a| a.name)
        .collect();
    let ext = p.external_ids.as_ref();
    let doi = ext.and_then(|e| e.doi.clone());
    let oa_url = p
        .open_access_pdf
        .and_then(|o| o.url)
        .or_else(|| {
            ext.and_then(|e| {
                e.arxiv
                    .as_ref()
                    .map(|id| format!("https://arxiv.org/pdf/{id}.pdf"))
            })
        });
    Some(PaperRecord {
        source: "semantic_scholar".into(),
        source_id: p.paper_id,
        title,
        authors,
        year: p.year,
        abstract_text: p.abstract_text,
        doi,
        citations: p.citation_count,
        oa_url,
    })
}

#[async_trait::async_trait]
impl PaperSource for SemanticScholarSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        let cap = max_results.min(1000);
        let mut collected = Vec::new();
        let mut offset = 0usize;
        let page = 100usize;
        let mut last_req = None;
        let interval = if self.api_key.is_some() {
            Duration::from_millis(1100)
        } else {
            Duration::from_millis(3500)
        };

        while collected.len() < cap {
            throttle(interval, &mut last_req).await;

            let limit = (cap - collected.len()).min(page);
            let url = format!(
                "https://api.semanticscholar.org/graph/v1/paper/search?query={}&offset={offset}&limit={limit}&fields=paperId,title,authors,year,abstract,externalIds,citationCount,openAccessPdf",
                urlencoding::encode(query),
            );

            let header_pairs = self.headers();
            let hdrs: Vec<(&str, &str)> = header_pairs
                .iter()
                .map(|(k, v)| (*k, v.as_str()))
                .collect();

            let resp = get_with_retry(&self.client, &url, &hdrs).await?;
            let body = resp.text().await?;
            let parsed: Response = serde_json::from_str(&body).map_err(|e| {
                anyhow::anyhow!(
                    "Semantic Scholar parse error: {e}; body: {}",
                    &body[..body.len().min(200)]
                )
            })?;

            let batch: Vec<PaperRecord> = parsed
                .data
                .into_iter()
                .filter_map(paper_to_record)
                .collect();

            if batch.is_empty() {
                break;
            }

            let n = batch.len();
            collected.extend(batch);
            offset += n;

            if n < limit {
                break;
            }
        }

        Ok(collected)
    }

    fn name(&self) -> &str {
        "semantic_scholar"
    }
}
