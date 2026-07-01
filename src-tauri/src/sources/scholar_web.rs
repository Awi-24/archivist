use super::brave::BraveSearchSource;
use super::credentials::SourceCredentials;
use super::duckduckgo::DuckDuckGoSource;
use super::web;
use super::{dedupe, PaperRecord, PaperSource};

/// Web discovery tuned for academic portals (Scholar-style queries via Brave/Serper/DuckDuckGo).
pub struct ScholarWebSource {
    creds: SourceCredentials,
    ddg: DuckDuckGoSource,
}

impl ScholarWebSource {
    pub fn new(creds: SourceCredentials) -> Self {
        Self {
            creds,
            ddg: DuckDuckGoSource::new(),
        }
    }

    pub fn is_available(_creds: &SourceCredentials) -> bool {
        // DuckDuckGo HTML is always available; Brave/Serper/Tavily used when keys are set.
        true
    }

    fn scholar_queries(query: &str) -> Vec<String> {
        vec![
            format!("site:scholar.google.com {query}"),
            format!("{query} filetype:pdf"),
            format!("site:arxiv.org {query}"),
            format!("{query} systematic review PDF"),
        ]
    }

    async fn search_one_backend(
        &self,
        q: &str,
        n: usize,
    ) -> anyhow::Result<Vec<PaperRecord>> {
        if let Some(brave) = BraveSearchSource::from_credentials(&self.creds) {
            if let Ok(r) = brave.search_query(q, n).await {
                if !r.is_empty() {
                    return Ok(r);
                }
            }
        }
        if let Some(key) = &self.creds.serper_key {
            if let Ok(r) = web::search_serper_query(q, n, key).await {
                if !r.is_empty() {
                    return Ok(r);
                }
            }
        }
        if let Some(key) = &self.creds.tavily_key {
            if let Ok(r) = web::search_tavily_query(q, n, key).await {
                if !r.is_empty() {
                    return Ok(r);
                }
            }
        }
        self.ddg.search_query(q, n).await
    }
}

#[async_trait::async_trait]
impl PaperSource for ScholarWebSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        let templates = Self::scholar_queries(query);
        let per_query = (max_results / templates.len()).max(5);
        let mut collected = Vec::new();
        let mut errors = Vec::new();

        for q in templates {
            if collected.len() >= max_results {
                break;
            }
            let need = max_results - collected.len();
            match self.search_one_backend(&q, need.min(per_query)).await {
                Ok(batch) if !batch.is_empty() => {
                    collected.extend(batch);
                    collected = dedupe(collected);
                    collected.truncate(max_results);
                }
                Ok(_) => {}
                Err(e) => errors.push(format!("{q}: {e}")),
            }
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        }

        if collected.is_empty() && !errors.is_empty() {
            anyhow::bail!("scholar_web: {}", errors.join("; "));
        }

        Ok(collected)
    }

    fn name(&self) -> &str {
        "scholar_web"
    }
}
