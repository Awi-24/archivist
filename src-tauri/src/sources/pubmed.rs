use serde::Deserialize;

use super::{PaperRecord, PaperSource};

pub struct PubMedSource {
    email: String,
    client: reqwest::Client,
}

impl PubMedSource {
    pub fn new(email: String) -> Self {
        Self { email, client: reqwest::Client::new() }
    }
}

#[derive(Deserialize)]
struct ESearchResult {
    esearchresult: ESearchInner,
}

#[derive(Deserialize)]
struct ESearchInner {
    idlist: Vec<String>,
}

#[derive(Deserialize)]
struct ESummaryResult {
    result: serde_json::Value,
}

fn parse_doi_from_elocation(eloc: &str) -> Option<String> {
    let lower = eloc.to_lowercase();
    if let Some(pos) = lower.find("doi:") {
        return Some(eloc[pos + 4..].trim().to_string());
    }
    if let Some(pos) = lower.find("[doi]") {
        return Some(eloc[..pos].trim().to_string());
    }
    None
}

fn parse_year(pubdate: &str) -> Option<i64> {
    pubdate.split_whitespace().next()?.parse().ok()
}

async fn esummary_batch(
    client: &reqwest::Client,
    ids: &[String],
    email: &str,
) -> anyhow::Result<Vec<PaperRecord>> {
    let summary_url = format!(
        "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi?db=pubmed&id={}&retmode=json&tool=archivist&email={}",
        ids.join(","),
        urlencoding::encode(email),
    );
    let summary: ESummaryResult = client.get(&summary_url).send().await?.json().await?;
    let result_obj = match summary.result.as_object() {
        Some(o) => o,
        None => return Ok(vec![]),
    };

    Ok(ids
        .iter()
        .filter_map(|id| {
            let item = result_obj.get(id)?;
            let title = item["title"].as_str()?.to_string();
            if title.is_empty() {
                return None;
            }
            let authors: Vec<String> = item["authors"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a["name"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let year = item["pubdate"].as_str().and_then(parse_year);
            let doi = item["elocationid"]
                .as_str()
                .and_then(parse_doi_from_elocation);
            Some(PaperRecord {
                source: "pubmed".into(),
                source_id: id.clone(),
                title,
                authors,
                year,
                abstract_text: None,
                doi,
                citations: None,
                oa_url: None,
            })
        })
        .collect())
}

#[async_trait::async_trait]
impl PaperSource for PubMedSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        let retmax = max_results.min(10_000);
        let mut search_url = format!(
            "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi?db=pubmed&term={}&retmax={retmax}&retmode=json&tool=archivist",
            urlencoding::encode(query),
        );
        if !self.email.is_empty() {
            search_url.push_str(&format!("&email={}", urlencoding::encode(&self.email)));
        }

        let search: ESearchResult = self.client.get(&search_url).send().await?.json().await?;
        let ids = search.esearchresult.idlist;
        if ids.is_empty() {
            return Ok(vec![]);
        }

        let mut collected = Vec::new();
        for chunk in ids.chunks(200) {
            if collected.len() >= max_results {
                break;
            }
            let batch = esummary_batch(&self.client, chunk, &self.email).await?;
            collected.extend(batch);
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        }

        collected.truncate(max_results);
        Ok(collected)
    }

    fn name(&self) -> &str {
        "pubmed"
    }
}
