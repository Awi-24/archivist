use serde::Deserialize;

use super::credentials::SourceCredentials;
use super::http_util::{get_with_retry, throttle};
use super::{PaperRecord, PaperSource};
use std::time::Duration;

pub struct OpenAlexSource {
    email: String,
    api_key: Option<String>,
    client: reqwest::Client,
}

impl OpenAlexSource {
    pub fn from_credentials(creds: &SourceCredentials) -> Self {
        Self {
            email: creds.email.clone(),
            api_key: creds.openalex_api_key.clone(),
            client: reqwest::Client::new(),
        }
    }
}

#[derive(Deserialize)]
struct Response {
    results: Vec<Work>,
    meta: Option<Meta>,
}

#[derive(Deserialize)]
struct Meta {
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Work {
    id: String,
    title: Option<String>,
    authorships: Option<Vec<Authorship>>,
    publication_year: Option<i64>,
    abstract_inverted_index: Option<serde_json::Value>,
    doi: Option<String>,
    cited_by_count: Option<i64>,
    open_access: Option<OpenAccess>,
}

#[derive(Deserialize)]
struct Authorship {
    author: Author,
}

#[derive(Deserialize)]
struct Author {
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct OpenAccess {
    oa_url: Option<String>,
}

fn reconstruct_abstract(inv: &serde_json::Value) -> Option<String> {
    let obj = inv.as_object()?;
    let mut positions: Vec<(usize, &str)> = Vec::new();
    for (word, pos_val) in obj {
        for p in pos_val.as_array()? {
            if let Some(n) = p.as_u64() {
                positions.push((n as usize, word.as_str()));
            }
        }
    }
    if positions.is_empty() {
        return None;
    }
    positions.sort_unstable_by_key(|(p, _)| *p);
    Some(positions.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(" "))
}

fn strip_doi(doi: &str) -> String {
    doi.trim_start_matches("https://doi.org/")
        .trim_start_matches("http://doi.org/")
        .to_string()
}

fn strip_id(id: &str) -> String {
    id.trim_start_matches("https://openalex.org/").to_string()
}

fn work_to_record(w: Work) -> Option<PaperRecord> {
    let title = w.title?;
    let source_id = strip_id(&w.id);
    let authors = w
        .authorships
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| a.author.display_name)
        .collect();
    let abstract_text = w
        .abstract_inverted_index
        .as_ref()
        .and_then(reconstruct_abstract);
    let doi = w.doi.as_deref().map(strip_doi);
    let oa_url = w.open_access.and_then(|oa| oa.oa_url);
    Some(PaperRecord {
        source: "openalex".into(),
        source_id,
        title,
        authors,
        year: w.publication_year,
        abstract_text,
        doi,
        citations: w.cited_by_count,
        oa_url,
    })
}

#[async_trait::async_trait]
impl PaperSource for OpenAlexSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        let mut collected = Vec::new();
        let mut cursor: Option<String> = None;
        let mut last_req = None;
        // With API key: ~10 rps; polite pool: slower
        let interval = if self.api_key.is_some() {
            Duration::from_millis(120)
        } else {
            Duration::from_millis(400)
        };

        while collected.len() < max_results {
            throttle(interval, &mut last_req).await;

            let per_page = (max_results - collected.len()).min(200);
            let mut url = format!(
                "https://api.openalex.org/works?search={}&per-page={}&select=id,title,authorships,publication_year,abstract_inverted_index,doi,cited_by_count,open_access",
                urlencoding::encode(query),
                per_page
            );
            if !self.email.is_empty() {
                url.push_str(&format!("&mailto={}", urlencoding::encode(&self.email)));
            }
            if let Some(key) = &self.api_key {
                url.push_str(&format!("&api_key={}", urlencoding::encode(key)));
            }
            if let Some(c) = &cursor {
                url.push_str(&format!("&cursor={}", urlencoding::encode(c)));
            }

            let resp = get_with_retry(&self.client, &url, &[]).await?;
            let body = resp.text().await?;
            let parsed: Response = serde_json::from_str(&body).map_err(|e| {
                anyhow::anyhow!("OpenAlex parse error: {e}; body: {}", &body[..body.len().min(200)])
            })?;

            let batch: Vec<PaperRecord> = parsed
                .results
                .into_iter()
                .filter_map(work_to_record)
                .collect();

            if batch.is_empty() {
                break;
            }

            collected.extend(batch);
            cursor = parsed.meta.and_then(|m| m.next_cursor);
            if cursor.is_none() {
                break;
            }
        }

        collected.truncate(max_results);
        Ok(collected)
    }

    fn name(&self) -> &str {
        "openalex"
    }
}
