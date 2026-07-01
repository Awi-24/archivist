use serde::Deserialize;

use super::credentials::SourceCredentials;
use super::http_util::{get_with_retry, throttle};
use super::{PaperRecord, PaperSource};
use std::time::Duration;

pub struct IeeeSource {
    api_key: String,
    client: reqwest::Client,
}

impl IeeeSource {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }

    pub fn from_credentials(creds: &SourceCredentials) -> Option<Self> {
        creds
            .ieee_api_key
            .clone()
            .filter(|k| !k.is_empty())
            .map(Self::new)
    }
}

#[derive(Deserialize)]
struct Response {
    articles: Option<Vec<Article>>,
    total_records: Option<u64>,
}

#[derive(Deserialize)]
struct Article {
    title: Option<String>,
    abstract_text: Option<String>,
    #[serde(rename = "publication_year")]
    year: Option<i64>,
    doi: Option<String>,
    pdf_url: Option<String>,
    article_number: Option<String>,
    authors: Option<Authors>,
}

#[derive(Deserialize)]
struct Authors {
    authors: Option<Vec<IeeeAuthor>>,
}

#[derive(Deserialize)]
struct IeeeAuthor {
    #[serde(rename = "full_name")]
    full_name: Option<String>,
}

fn parse_article(a: Article) -> Option<PaperRecord> {
    let title = a.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let authors = a
        .authors
        .and_then(|w| w.authors)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|au| au.full_name)
        .collect();
    let source_id = a
        .article_number
        .or_else(|| a.doi.clone())
        .unwrap_or_else(|| title.chars().take(40).collect());
    Some(PaperRecord {
        source: "ieee".into(),
        source_id,
        title,
        authors,
        year: a.year,
        abstract_text: a.abstract_text,
        doi: a.doi,
        citations: None,
        oa_url: a.pdf_url,
    })
}

#[async_trait::async_trait]
impl PaperSource for IeeeSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        let mut collected = Vec::new();
        let mut start = 1usize;
        let page_size = 200usize;
        let mut last_req = None;
        let interval = Duration::from_millis(500);

        while collected.len() < max_results {
            throttle(interval, &mut last_req).await;

            let max_records = (max_results - collected.len()).min(page_size);
            let url = format!(
                "https://ieeexploreapi.ieee.org/api/v1/search/articles?apikey={}&format=json&max_records={max_records}&start_record={start}&querytext={}",
                urlencoding::encode(&self.api_key),
                urlencoding::encode(query),
            );

            let resp = get_with_retry(&self.client, &url, &[]).await?;
            let body = resp.text().await?;
            let parsed: Response = serde_json::from_str(&body).map_err(|e| {
                anyhow::anyhow!(
                    "IEEE parse error: {e}; body: {}",
                    &body[..body.len().min(200)]
                )
            })?;

            let batch: Vec<PaperRecord> = parsed
                .articles
                .unwrap_or_default()
                .into_iter()
                .filter_map(parse_article)
                .collect();

            if batch.is_empty() {
                break;
            }

            let n = batch.len();
            collected.extend(batch);
            start += n;

            if n < max_records {
                break;
            }
            if let Some(total) = parsed.total_records {
                if start > total as usize {
                    break;
                }
            }
        }

        collected.truncate(max_results);
        Ok(collected)
    }

    fn name(&self) -> &str {
        "ieee"
    }
}
