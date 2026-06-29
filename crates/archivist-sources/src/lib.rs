#![allow(dead_code)]

use std::collections::HashMap;

use archivist_core::{traits::Source, types::{Query, Record}, ArchivistError, ScreeningState};
use async_trait::async_trait;
use chrono::Utc;
use serde::Deserialize;
use uuid::Uuid;

// ── OpenAlex ─────────────────────────────────────────────────────────────────

pub struct OpenAlexSource {
    client: reqwest::Client,
    mailto: String,
    max_results: Option<usize>,
    /// When true, searches title + abstract (slower). Default: title only.
    include_abstract_search: bool,
}

impl OpenAlexSource {
    /// `mailto` is required by OpenAlex for the "polite pool" (higher rate limits).
    /// It must come from user config — never hardcoded.
    pub fn new(mailto: impl Into<String>) -> Self {
        Self {
            client: reqwest::Client::new(),
            mailto: mailto.into(),
            max_results: None,
            include_abstract_search: false,
        }
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.max_results = Some(limit);
        self
    }

    /// Also search abstract text, not just titles (slower but more thorough).
    pub fn with_abstract_search(mut self) -> Self {
        self.include_abstract_search = true;
        self
    }
}

// ── OpenAlex API response types ───────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct OaResponse {
    meta: OaMeta,
    results: Vec<OaWork>,
}

#[derive(Debug, Deserialize)]
struct OaMeta {
    count: u64,
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OaWork {
    id: String,
    title: Option<String>,
    publication_year: Option<i32>,
    doi: Option<String>,
    authorships: Option<Vec<OaAuthorship>>,
    abstract_inverted_index: Option<HashMap<String, Vec<usize>>>,
}

#[derive(Debug, Deserialize)]
struct OaAuthorship {
    author: Option<OaAuthor>,
}

#[derive(Debug, Deserialize)]
struct OaAuthor {
    display_name: Option<String>,
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Reconstructs a plain-text abstract from OpenAlex's inverted index format.
/// OpenAlex stores abstracts as {word: [position, ...]} to avoid scraping concerns.
fn reconstruct_abstract(inverted: &HashMap<String, Vec<usize>>) -> Option<String> {
    if inverted.is_empty() {
        return None;
    }
    let max_pos = inverted.values().flatten().copied().max()? + 1;
    let mut words = vec![String::new(); max_pos];
    for (word, positions) in inverted {
        for &pos in positions {
            if pos < max_pos {
                words[pos] = word.clone();
            }
        }
    }
    let text = words.join(" ").trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

fn normalize_work(work: OaWork, review_id: Uuid) -> Record {
    let source_id = work.id
        .trim_start_matches("https://openalex.org/")
        .to_string();

    let doi = work.doi.map(|d| {
        d.trim_start_matches("https://doi.org/").to_string()
    });

    let authors: Vec<String> = work
        .authorships
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| a.author?.display_name)
        .collect();

    let abstract_text = work
        .abstract_inverted_index
        .as_ref()
        .and_then(reconstruct_abstract);

    Record {
        id: Uuid::new_v4(),
        review_id,
        title: work.title.unwrap_or_else(|| "[No title]".to_string()),
        authors,
        year: work.publication_year,
        doi,
        abstract_text,
        source: "openalex".to_string(),
        source_id,
        screening_state: ScreeningState::Identified.as_str().to_string(),
        created_at: Utc::now(),
    }
}

// ── Source impl ───────────────────────────────────────────────────────────────

#[async_trait]
impl Source for OpenAlexSource {
    fn name(&self) -> &str {
        "openalex"
    }

    async fn search(&self, query: &Query) -> Result<Vec<Record>, ArchivistError> {
        let mut records: Vec<Record> = Vec::new();
        let per_page: u64 = 200;
        let cap = self.max_results.map(|m| m as u64).unwrap_or(u64::MAX);

        // Page 1 — also reveals total count
        let first = self.fetch_page(query, 1, per_page).await?;
        let total = first.meta.count;
        let to_fetch = total.min(cap);

        eprintln!(
            "[openalex] {} total results; fetching up to {}",
            total, to_fetch
        );

        for work in first.results {
            if records.len() as u64 >= cap { break; }
            records.push(normalize_work(work, query.review_id));
        }

        let total_pages = ((to_fetch + per_page - 1) / per_page).min(50); // OpenAlex max: page 50

        for page in 2..=total_pages {
            if records.len() as u64 >= cap { break; }

            eprintln!(
                "[openalex] page {}/{} ({} fetched)",
                page, total_pages, records.len()
            );

            // Polite pool: small pause between pages
            tokio::time::sleep(std::time::Duration::from_millis(120)).await;

            let resp = self.fetch_page(query, page, per_page).await?;

            if resp.results.is_empty() { break; }

            for work in resp.results {
                if records.len() as u64 >= cap { break; }
                records.push(normalize_work(work, query.review_id));
            }
        }

        eprintln!("[openalex] fetched {} records total", records.len());
        Ok(records)
    }
}

impl OpenAlexSource {
    async fn fetch_page(
        &self,
        query: &Query,
        page: u64,
        per_page: u64,
    ) -> Result<OaResponse, ArchivistError> {
        // Using filter= instead of search= because the full-text search= endpoint
        // has a much shorter timeout budget on OpenAlex's side.
        // Wrap in quotes so multi-word queries are treated as phrase search, not OR.
        // filter=title.search:"deep learning" → articles whose title contains that phrase.
        let expr = query.expression.as_str();
        let filter = if self.include_abstract_search {
            format!(
                "title.search:\"{}\",abstract.search:\"{}\"",
                expr, expr
            )
        } else {
            format!("title.search:\"{}\"", expr)
        };

        let resp = self
            .client
            .get("https://api.openalex.org/works")
            .query(&[
                ("filter", filter.as_str()),
                ("per_page", &per_page.to_string()),
                ("page", &page.to_string()),
                ("mailto", self.mailto.as_str()),
            ])
            .header(
                "User-Agent",
                format!("archivist/0.1 (mailto:{})", self.mailto),
            )
            .send()
            .await
            .map_err(|e| ArchivistError::Http(e.to_string()))?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(ArchivistError::Source {
                name: "openalex".into(),
                message: format!("HTTP {}: {}", status, body),
            });
        }

        resp.json::<OaResponse>()
            .await
            .map_err(|e| ArchivistError::Http(e.to_string()))
    }
}

// ── Semantic Scholar ─────────────────────────────────────────────────────────
// API docs: https://api.semanticscholar.org/api-docs/graph#tag/Paper-Data/operation/get_graph_get_paper_search
// Free, no auth required. Rate limit: 100 req/s (with key) or ~1 req/s (without).
// Supports boolean queries: "deep learning" AND retinopathy

pub struct SemanticScholarSource {
    client: reqwest::Client,
    api_key: Option<String>,
    max_results: Option<usize>,
}

impl SemanticScholarSource {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            api_key: None,
            max_results: None,
        }
    }

    pub fn with_api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.max_results = Some(limit);
        self
    }
}

impl Default for SemanticScholarSource {
    fn default() -> Self {
        Self::new()
    }
}

// ── Semantic Scholar response types ──────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct S2Response {
    total: u64,
    #[serde(default)]
    next: Option<u64>,
    data: Vec<S2Paper>,
}

#[derive(Debug, Deserialize)]
struct S2Paper {
    #[serde(rename = "paperId")]
    paper_id: String,
    title: Option<String>,
    year: Option<i32>,
    #[serde(rename = "externalIds")]
    external_ids: Option<S2ExternalIds>,
    authors: Option<Vec<S2Author>>,
    #[serde(rename = "abstract")]
    abstract_text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct S2ExternalIds {
    #[serde(rename = "DOI")]
    doi: Option<String>,
}

#[derive(Debug, Deserialize)]
struct S2Author {
    name: Option<String>,
}

fn normalize_s2(paper: S2Paper, review_id: Uuid) -> Record {
    let doi = paper.external_ids.and_then(|e| e.doi);
    let authors: Vec<String> = paper
        .authors
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| a.name)
        .collect();

    Record {
        id: Uuid::new_v4(),
        review_id,
        title: paper.title.unwrap_or_else(|| "[No title]".to_string()),
        authors,
        year: paper.year,
        doi,
        abstract_text: paper.abstract_text,
        source: "semanticscholar".to_string(),
        source_id: paper.paper_id,
        screening_state: ScreeningState::Identified.as_str().to_string(),
        created_at: Utc::now(),
    }
}

#[async_trait]
impl Source for SemanticScholarSource {
    fn name(&self) -> &str {
        "semanticscholar"
    }

    async fn search(&self, query: &Query) -> Result<Vec<Record>, ArchivistError> {
        let limit_per_req: u64 = 100;
        let cap = self.max_results.map(|m| m as u64).unwrap_or(u64::MAX);
        let mut records: Vec<Record> = Vec::new();
        let mut offset: u64 = 0;

        // First page to get total
        let first = self.fetch_page(query, offset, limit_per_req).await?;
        let total = first.total;
        let to_fetch = total.min(cap);

        eprintln!(
            "[semanticscholar] {} total results; fetching up to {}",
            total, to_fetch
        );

        for paper in first.data {
            if records.len() as u64 >= cap { break; }
            records.push(normalize_s2(paper, query.review_id));
        }

        offset = limit_per_req;

        while offset < to_fetch && (records.len() as u64) < cap {
            eprintln!(
                "[semanticscholar] offset {} ({} fetched)",
                offset, records.len()
            );

            tokio::time::sleep(std::time::Duration::from_millis(200)).await;

            let resp = self.fetch_page(query, offset, limit_per_req).await?;
            if resp.data.is_empty() { break; }

            for paper in resp.data {
                if records.len() as u64 >= cap { break; }
                records.push(normalize_s2(paper, query.review_id));
            }

            match resp.next {
                Some(next_offset) => offset = next_offset,
                None => break,
            }
        }

        eprintln!("[semanticscholar] fetched {} records total", records.len());
        Ok(records)
    }
}

impl SemanticScholarSource {
    async fn fetch_page(
        &self,
        query: &Query,
        offset: u64,
        limit: u64,
    ) -> Result<S2Response, ArchivistError> {
        let fields = "title,year,authors,externalIds,abstract";

        // Retry up to 4 times on 429, doubling delay each time (1s → 2s → 4s → 8s)
        let mut delay_ms = 1_000u64;
        for attempt in 0..=3 {
            let mut req = self
                .client
                .get("https://api.semanticscholar.org/graph/v1/paper/search")
                .query(&[
                    ("query", query.expression.as_str()),
                    ("offset", &offset.to_string()),
                    ("limit", &limit.to_string()),
                    ("fields", fields),
                ]);

            if let Some(key) = &self.api_key {
                req = req.header("x-api-key", key);
            }

            let resp = req
                .send()
                .await
                .map_err(|e| ArchivistError::Http(e.to_string()))?;

            let status = resp.status();

            if status.as_u16() == 429 {
                if attempt == 3 {
                    let body = resp.text().await.unwrap_or_default();
                    return Err(ArchivistError::Source {
                        name: "semanticscholar".into(),
                        message: format!("rate limit after 4 attempts: {}", body),
                    });
                }
                eprintln!(
                    "[semanticscholar] rate limited; retrying in {}s (attempt {})",
                    delay_ms / 1000,
                    attempt + 1
                );
                tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                delay_ms *= 2;
                continue;
            }

            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                return Err(ArchivistError::Source {
                    name: "semanticscholar".into(),
                    message: format!("HTTP {}: {}", status, body),
                });
            }

            return resp
                .json::<S2Response>()
                .await
                .map_err(|e| ArchivistError::Http(e.to_string()));
        }

        unreachable!()
    }
}

// ── PubMed ───────────────────────────────────────────────────────────────────

pub struct PubMedSource {
    client: reqwest::Client,
    api_key: Option<String>,
}

impl PubMedSource {
    pub fn new(api_key: Option<String>) -> Self {
        Self { client: reqwest::Client::new(), api_key }
    }
}

#[async_trait]
impl Source for PubMedSource {
    fn name(&self) -> &str {
        "pubmed"
    }

    async fn search(&self, _query: &Query) -> Result<Vec<Record>, ArchivistError> {
        // Phase 1 (secondary): esearch → efetch pipeline
        todo!("PubMed connector — implement in Phase 1")
    }
}
