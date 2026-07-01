use serde::Deserialize;

use super::{strip_tags, PaperRecord, PaperSource};

pub struct CrossrefSource {
    email: String,
    client: reqwest::Client,
}

impl CrossrefSource {
    pub fn new(email: String) -> Self {
        Self { email, client: reqwest::Client::new() }
    }
}

#[derive(Deserialize)]
struct Response {
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "DOI")]
    doi: Option<String>,
    title: Option<Vec<String>>,
    author: Option<Vec<CAuthor>>,
    published: Option<Published>,
    #[serde(rename = "abstract")]
    abstract_text: Option<String>,
    #[serde(rename = "is-referenced-by-count")]
    cited_by: Option<i64>,
}

#[derive(Deserialize)]
struct CAuthor {
    given: Option<String>,
    family: Option<String>,
}

#[derive(Deserialize)]
struct Published {
    #[serde(rename = "date-parts")]
    date_parts: Vec<Vec<i64>>,
}

fn author_name(a: &CAuthor) -> String {
    match (&a.given, &a.family) {
        (Some(g), Some(f)) => format!("{f}, {g}"),
        (None, Some(f)) => f.clone(),
        (Some(g), None) => g.clone(),
        (None, None) => String::new(),
    }
}

#[async_trait::async_trait]
impl PaperSource for CrossrefSource {
    async fn search(&self, query: &str, max_results: usize) -> anyhow::Result<Vec<PaperRecord>> {
        let mut url = format!(
            "https://api.crossref.org/works?query={}&rows={}&select=DOI,title,author,published,abstract,is-referenced-by-count",
            urlencoding::encode(query),
            max_results.min(1000)
        );
        if !self.email.is_empty() {
            url.push_str(&format!("&mailto={}", urlencoding::encode(&self.email)));
        }

        let resp: Response = self.client.get(&url).send().await?.json().await?;

        let records = resp
            .message
            .items
            .into_iter()
            .filter_map(|item| {
                let doi = item.doi?;
                let title = item
                    .title
                    .as_deref()
                    .and_then(|v| v.first())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())?;
                let authors = item
                    .author
                    .unwrap_or_default()
                    .iter()
                    .map(author_name)
                    .filter(|s| !s.is_empty())
                    .collect();
                let year = item
                    .published
                    .as_ref()
                    .and_then(|p| p.date_parts.first())
                    .and_then(|dp| dp.first())
                    .copied();
                let abstract_text = item
                    .abstract_text
                    .as_deref()
                    .map(strip_tags)
                    .filter(|s| !s.is_empty());
                let source_id = doi.clone();
                Some(PaperRecord {
                    source: "crossref".into(),
                    source_id,
                    title,
                    authors,
                    year,
                    abstract_text,
                    doi: Some(doi),
                    citations: item.cited_by,
                    oa_url: None,
                })
            })
            .collect();

        Ok(records)
    }

    fn name(&self) -> &str {
        "crossref"
    }
}
