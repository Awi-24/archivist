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
pub mod search;
pub mod semantic_scholar;
pub mod web;

// ── Shared record type ────────────────────────────────────────────────────────

/// Strip common DOI URL prefixes for dedup and lookups.
pub fn normalize_doi(doi: &str) -> String {
    doi.trim()
        .strip_prefix("https://doi.org/")
        .or_else(|| doi.strip_prefix("http://doi.org/"))
        .or_else(|| doi.strip_prefix("https://dx.doi.org/"))
        .or_else(|| doi.strip_prefix("http://dx.doi.org/"))
        .or_else(|| doi.strip_prefix("doi:"))
        .unwrap_or(doi.trim())
        .to_string()
}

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

// ── Cross-source deduplication ─────────────────────────────────────────────────

/// Normalize title for fuzzy duplicate matching (strips punctuation, collapses whitespace).
pub fn normalize_title_key(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn dedupe(records: Vec<PaperRecord>) -> Vec<PaperRecord> {
    let mut by_doi: HashMap<String, PaperRecord> = HashMap::new();
    let mut by_title: HashMap<String, PaperRecord> = HashMap::new();

    for rec in records {
        if let Some(doi) = rec.doi.as_deref().filter(|s| !s.is_empty()) {
            let key = normalize_doi(doi).to_lowercase();
            let entry = by_doi.entry(key).or_insert_with(|| rec.clone());
            if score(&rec) > score(entry) {
                *entry = rec;
            }
        } else {
            let key = normalize_title_key(&rec.title);
            if key.len() < 8 {
                by_title.insert(format!("__raw_{}", by_title.len()), rec);
                continue;
            }
            let entry = by_title.entry(key).or_insert_with(|| rec.clone());
            if score(&rec) > score(entry) {
                *entry = rec;
            }
        }
    }

    let mut result: Vec<PaperRecord> = by_doi.into_values().collect();
    result.extend(by_title.into_values());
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

#[cfg(test)]
mod dedupe_tests {
    use super::*;

    #[test]
    fn dedupes_by_normalized_title_without_doi() {
        let a = PaperRecord {
            source: "openalex".into(),
            source_id: "1".into(),
            title: "Agentic AI Long-Term Memory".into(),
            authors: vec![],
            year: Some(2024),
            abstract_text: Some("abstract".into()),
            doi: None,
            citations: None,
            oa_url: None,
        };
        let b = PaperRecord {
            source: "crossref".into(),
            source_id: "2".into(),
            title: "Agentic AI Long Term Memory".into(),
            authors: vec![],
            year: Some(2024),
            abstract_text: None,
            doi: None,
            citations: None,
            oa_url: None,
        };
        let out = dedupe(vec![a, b]);
        assert_eq!(out.len(), 1);
        assert!(out[0].abstract_text.is_some());
    }
}
