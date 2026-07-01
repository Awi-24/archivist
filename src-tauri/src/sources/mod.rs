use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub mod aggregate;
pub mod brave;
pub mod credentials;
pub mod crossref;
pub mod duckduckgo;
pub mod http_util;
pub mod ieee;
pub mod openalex;
pub mod pubmed;
pub mod scholar_web;
pub mod scrape;
pub mod scihub;
pub mod semantic_scholar;
pub mod web;

// ── Shared record type ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaperRecord {
    pub source: String,
    pub source_id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i64>,
    pub abstract_text: Option<String>,
    pub doi: Option<String>,
    pub citations: Option<i64>,
    pub oa_url: Option<String>,
}

impl PaperRecord {
    pub fn to_new_paper(&self, review_id: &str) -> crate::storage::models::NewPaper {
        crate::storage::models::NewPaper {
            review_id: review_id.to_string(),
            source: self.source.clone(),
            source_id: self.source_id.clone(),
            title: self.title.clone(),
            authors: serde_json::to_string(&self.authors).unwrap_or_else(|_| "[]".to_string()),
            year: self.year,
            abstract_text: self.abstract_text.clone(),
            doi: self.doi.clone(),
            citations: self.citations,
            oa_url: self.oa_url.clone(),
        }
    }
}

// ── Source trait ──────────────────────────────────────────────────────────────

#[async_trait::async_trait]
pub trait PaperSource: Send + Sync {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>>;
    fn name(&self) -> &str;
}

// ── Cross-source deduplication by DOI ────────────────────────────────────────

pub fn dedupe(records: Vec<PaperRecord>) -> Vec<PaperRecord> {
    let mut by_doi: HashMap<String, PaperRecord> = HashMap::new();
    let mut no_doi: Vec<PaperRecord> = Vec::new();

    for rec in records {
        match rec.doi.as_deref() {
            Some(doi) if !doi.is_empty() => {
                let key = doi.to_lowercase();
                // Prefer record with more metadata
                let entry = by_doi.entry(key).or_insert_with(|| rec.clone());
                if score(&rec) > score(entry) {
                    *entry = rec;
                }
            }
            _ => no_doi.push(rec),
        }
    }

    let mut result: Vec<PaperRecord> = by_doi.into_values().collect();
    result.extend(no_doi);
    result
}

fn score(r: &PaperRecord) -> u8 {
    let mut s = 0u8;
    if r.abstract_text.as_deref().is_some_and(|a| !a.is_empty()) { s += 4; }
    if r.citations.is_some() { s += 2; }
    if r.oa_url.is_some() { s += 1; }
    s
}

/// Build all configured literature search sources (IEEE/web only when keys are set).
pub fn build_sources(creds: &credentials::SourceCredentials) -> Vec<Box<dyn PaperSource>> {
    let mut sources: Vec<Box<dyn PaperSource>> = vec![
        Box::new(openalex::OpenAlexSource::from_credentials(creds)),
        Box::new(semantic_scholar::SemanticScholarSource::from_credentials(creds)),
        Box::new(pubmed::PubMedSource::new(creds.email.clone())),
        Box::new(crossref::CrossrefSource::new(creds.email.clone())),
    ];
    if let Some(ieee) = ieee::IeeeSource::from_credentials(creds) {
        sources.push(Box::new(ieee));
    }
    if let Some(brave) = brave::BraveSearchSource::from_credentials(creds) {
        sources.push(Box::new(brave));
    }
    sources.push(Box::new(duckduckgo::DuckDuckGoSource::new()));
    if scholar_web::ScholarWebSource::is_available(creds) {
        sources.push(Box::new(scholar_web::ScholarWebSource::new(creds.clone())));
    }
    let web = web::WebSearchSource::new(creds.serper_key.clone(), creds.tavily_key.clone());
    if web.is_available() {
        sources.push(Box::new(web));
    }
    sources
}

/// Strip simple XML/HTML tags (used for Crossref JATS abstracts).
pub(crate) fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}
