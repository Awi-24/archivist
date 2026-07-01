use anyhow::Result;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// Build an ordered, deduplicated list of candidate PDF URLs for a paper.
pub fn pdf_candidate_urls(oa_url: Option<&str>, doi: Option<&str>) -> Vec<String> {
    let mut urls = Vec::new();
    let mut seen = HashSet::new();

    let mut push = |url: String| {
        let key = url.to_lowercase();
        if seen.insert(key) {
            urls.push(url);
        }
    };

    if let Some(u) = oa_url.filter(|s| !s.is_empty()) {
        push(u.to_string());
        for alt in url_alternatives(u) {
            push(alt);
        }
    }

    if let Some(doi) = doi.filter(|s| !s.is_empty()) {
        if let Some(arxiv) = arxiv_id_from_doi(doi) {
            push(format!("https://arxiv.org/pdf/{arxiv}.pdf"));
        }
        let bare = normalize_doi(doi);
        push(format!("https://doi.org/{bare}"));
    }

    urls.sort_by_key(|u| pdf_url_priority(u));
    urls
}

fn pdf_url_priority(url: &str) -> u8 {
    let u = url.to_lowercase();
    if u.contains("arxiv.org/pdf/") || u.ends_with(".pdf") {
        0
    } else if u.contains("/file?") && u.contains("type=printable")
        || u.contains("export.arxiv.org")
    {
        1
    } else if u.contains("openreview.net/pdf") {
        2
    } else if u.contains("arxiv.org/abs/") {
        9
    } else {
        5
    }
}

/// Legacy single-URL resolver; prefer `pdf_candidate_urls` + `fetch_pdf_with_fallbacks`.
#[allow(dead_code)]
pub fn resolve_pdf_url(oa_url: Option<&str>, doi: Option<&str>) -> Option<String> {
    pdf_candidate_urls(oa_url, doi).into_iter().next()
}

fn normalize_doi(doi: &str) -> String {
    doi.trim()
        .strip_prefix("https://doi.org/")
        .or_else(|| doi.strip_prefix("http://doi.org/"))
        .unwrap_or(doi)
        .to_string()
}

fn arxiv_id_from_doi(doi: &str) -> Option<String> {
    let lower = doi.to_lowercase();
    let pos = lower.find("arxiv.")?;
    let id = doi[pos + 6..].trim();
    let id = id.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.');
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

/// Derive alternate PDF URLs from a landing-page or malformed link.
pub fn url_alternatives(url: &str) -> Vec<String> {
    let mut alts = Vec::new();
    let url = url.trim();

    // arxiv.org/abs/ID → pdf
    if let Some(rest) = url.split("arxiv.org/abs/").nth(1) {
        let id = rest.split(['?', '#']).next().unwrap_or(rest).trim_end_matches('/');
        if !id.is_empty() {
            alts.push(format!("https://arxiv.org/pdf/{id}.pdf"));
        }
    }

    // arxiv.org/pdf/ID without .pdf suffix
    if url.contains("arxiv.org/pdf/") && !url.ends_with(".pdf") {
        let base = url.split(['?', '#']).next().unwrap_or(url).trim_end_matches('/');
        alts.push(format!("{base}.pdf"));
        if let Some(id) = url.split("arxiv.org/pdf/").nth(1) {
            let id = id.trim_end_matches(".pdf").split(['?', '#']).next().unwrap_or(id);
            alts.push(format!("https://export.arxiv.org/pdf/{id}.pdf"));
        }
    }

    // export.arxiv.org mirror
    if let Some(pdf) = arxiv_pdf_from_landing(url) {
        alts.push(pdf);
        if let Some(id) = arxiv_id_from_url(url) {
            alts.push(format!("https://export.arxiv.org/pdf/{id}.pdf"));
        }
    }

    // PLOS article page → printable PDF
    if url.contains("journals.plos.org") && url.contains("id=") && !url.contains("/file") {
        if let Some(id) = url.split("id=").nth(1).and_then(|s| s.split('&').next()) {
            alts.push(format!(
                "https://journals.plos.org/plosone/article/file?id={id}&type=printable"
            ));
        }
    }

    // ACL Anthology abstract page → PDF
    if url.contains("aclanthology.org/") && !url.ends_with(".pdf") {
        let path = url.split(['?', '#']).next().unwrap_or(url).trim_end_matches('/');
        if !path.ends_with(".pdf") {
            alts.push(format!("{path}.pdf"));
        }
    }

    // OpenReview forum → PDF
    if url.contains("openreview.net/forum?id=") {
        if let Some(id) = url.split("id=").nth(1).and_then(|s| s.split('&').next()) {
            alts.push(format!("https://openreview.net/pdf?id={id}"));
        }
    }

    // IEEE Xplore document → stamp PDF (best-effort)
    if url.contains("ieeexplore.ieee.org/document/") {
        if let Some(id) = url.split("/document/").nth(1).and_then(|s| s.split('/').next()) {
            alts.push(format!("https://ieeexplore.ieee.org/stampPDF/getPDF.jsp?arnumber={id}"));
        }
    }

    // semanticscholar.org paper page — try arxiv if embedded in URL path (rare)
    if url.contains("semanticscholar.org/paper/") {
        alts.push(url.replace("/paper/", "/content/pdf/"));
    }

    alts
}

fn arxiv_id_from_url(url: &str) -> Option<String> {
    if let Some(rest) = url.split("arxiv.org/abs/").nth(1) {
        let id = rest.split(['?', '#']).next()?.trim_end_matches('/');
        return (!id.is_empty()).then(|| id.to_string());
    }
    if let Some(rest) = url.split("arxiv.org/pdf/").nth(1) {
        let id = rest
            .trim_end_matches(".pdf")
            .split(['?', '#'])
            .next()?
            .trim_end_matches('/');
        return (!id.is_empty()).then(|| id.to_string());
    }
    None
}

fn arxiv_pdf_from_landing(url: &str) -> Option<String> {
    arxiv_id_from_url(url).map(|id| format!("https://arxiv.org/pdf/{id}.pdf"))
}

pub fn is_pdf_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 5 && &bytes[..5] == b"%PDF-"
}

pub fn looks_like_html(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    let h = head.trim_start();
    h.starts_with("<!")
        || h.starts_with("<html")
        || h.starts_with("<HTML")
        || h.to_ascii_lowercase().contains("<!doctype html")
}

pub fn manual_download_hints(doi: Option<&str>, oa_url: Option<&str>) -> String {
    let mut hints: Vec<String> = Vec::new();
    if let Some(d) = doi.filter(|s| !s.is_empty()) {
        let bare = crate::sources::normalize_doi(d);
        hints.push(format!("Publisher landing page: https://doi.org/{bare}"));
    }
    if let Some(u) = oa_url.filter(|s| !s.is_empty()) {
        hints.push(format!("OA link from search metadata: {u}"));
    }
    hints.push("Check Unpaywall (unpaywall.org), Google Scholar, or your university library proxy".into());
    hints.push("Request a copy from the corresponding author (ResearchGate / email)".into());
    hints.join(" · ")
}

/// Fetch PDF bytes from official/legal sources only (OA URL, arXiv, Unpaywall, publisher landing pages).
pub async fn fetch_pdf_with_fallbacks(
    client: &reqwest::Client,
    candidates: &[String],
    doi: Option<&str>,
    unpaywall_email: &str,
) -> Result<(Vec<u8>, String)> {
    let mut tried: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = candidates.iter().cloned().collect();
    let mut last_err: Option<anyhow::Error> = None;
    let mut fallback_doi = doi.map(|s| s.to_string());

    while let Some(url) = queue.pop_front() {
        let key = url.to_lowercase();
        if !tried.insert(key) {
            continue;
        }

        match fetch_one(client, &url).await {
            Ok((bytes, final_url)) if is_pdf_bytes(&bytes) => {
                return Ok((bytes, final_url));
            }
            Ok((bytes, final_url)) if looks_like_html(&bytes) => {
                last_err = Some(anyhow::anyhow!("HTML landing page: {final_url}"));
                let html = String::from_utf8_lossy(&bytes);
                let meta = crate::sources::scrape::extract_citation_meta(&html);
                if let Some(pdf) = meta.pdf_url {
                    let ak = pdf.to_lowercase();
                    if tried.insert(ak.clone()) {
                        queue.push_back(pdf);
                    }
                }
                if fallback_doi.is_none() {
                    fallback_doi = meta.doi.clone();
                }
                if let Some(d) = &meta.doi {
                    if let Some(arxiv) = arxiv_id_from_doi(d) {
                        let pdf = format!("https://arxiv.org/pdf/{arxiv}.pdf");
                        if tried.insert(pdf.to_lowercase()) {
                            queue.push_back(pdf);
                        }
                    }
                }
                if let Some(pdf) = arxiv_pdf_from_landing(&final_url) {
                    let ak = pdf.to_lowercase();
                    if tried.insert(ak) {
                        queue.push_back(pdf);
                    }
                }
                for alt in url_alternatives(&final_url) {
                    let ak = alt.to_lowercase();
                    if tried.insert(ak) {
                        queue.push_back(alt);
                    }
                }
                for alt in url_alternatives(&url) {
                    let ak = alt.to_lowercase();
                    if tried.insert(ak) {
                        queue.push_back(alt);
                    }
                }
            }
            Ok((bytes, final_url)) => {
                last_err = Some(anyhow::anyhow!(
                    "Not a PDF from {final_url} ({} bytes, magic={:?})",
                    bytes.len(),
                    &bytes[..bytes.len().min(8)]
                ));
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }

    // Unpaywall fallback when we have a DOI and polite-pool email
    let effective_doi = fallback_doi.as_deref().filter(|s| !s.is_empty());
    if let Some(doi) = effective_doi {
        if !unpaywall_email.is_empty() {
            if let Ok(Some(pdf_url)) = unpaywall_pdf_url(client, doi, unpaywall_email).await {
                if tried.insert(pdf_url.to_lowercase()) {
                    if let Ok((bytes, final_url)) = fetch_one(client, &pdf_url).await {
                        if is_pdf_bytes(&bytes) {
                            return Ok((bytes, final_url));
                        }
                        if looks_like_html(&bytes) {
                            for alt in url_alternatives(&final_url) {
                                if let Ok((b, u)) = fetch_one(client, &alt).await {
                                    if is_pdf_bytes(&b) {
                                        return Ok((b, u));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no PDF candidate URLs")))
}

async fn fetch_one(client: &reqwest::Client, url: &str) -> Result<(Vec<u8>, String)> {
    let resp = client
        .get(url)
        .header("User-Agent", "archivist/0.1 (systematic review tool)")
        .header("Accept", "application/pdf,application/octet-stream,*/*")
        .send()
        .await?;
    let final_url = resp.url().to_string();
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {} from {url}", resp.status());
    }
    Ok((resp.bytes().await?.to_vec(), final_url))
}

async fn unpaywall_pdf_url(
    client: &reqwest::Client,
    doi: &str,
    email: &str,
) -> Result<Option<String>> {
    let bare = normalize_doi(doi);
    let url = format!(
        "https://api.unpaywall.org/v2/{bare}?email={}",
        urlencoding::encode(email)
    );
    let resp = client
        .get(&url)
        .header("User-Agent", "archivist/0.1 (systematic review tool)")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let body: serde_json::Value = resp.json().await?;
    let pdf = body
        .pointer("/best_oa_location/url_for_pdf")
        .or_else(|| body.pointer("/best_oa_location/url"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    Ok(pdf)
}

#[allow(dead_code)]
pub async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let (bytes, _) = fetch_one(client, url).await?;
    if !is_pdf_bytes(&bytes) {
        anyhow::bail!("Response from {url} is not a PDF");
    }
    Ok(bytes)
}

pub fn extract_text(pdf_bytes: &[u8]) -> Result<String> {
    if !is_pdf_bytes(pdf_bytes) {
        anyhow::bail!("Invalid PDF header");
    }
    let text = pdf_extract::extract_text_from_mem(pdf_bytes)?;
    Ok(text)
}

/// Save PDF bytes to `{project_dir}/.archivist/pdfs/{paper_id}.pdf`.
pub fn save_to_project_dir(project_dir: &Path, paper_id: &str, pdf_bytes: &[u8]) -> Result<PathBuf> {
    let dir = crate::project::pdfs_dir(project_dir);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{paper_id}.pdf"));
    std::fs::write(&path, pdf_bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arxiv_abs_to_pdf_candidates() {
        let urls = pdf_candidate_urls(
            Some("https://arxiv.org/abs/2301.12345"),
            None,
        );
        assert!(urls.iter().any(|u| u.contains("arxiv.org/pdf/2301.12345")));
    }

    #[test]
    fn arxiv_doi_candidate() {
        let urls = pdf_candidate_urls(None, Some("10.48550/arXiv.2301.12345"));
        assert!(urls.iter().any(|u| u.contains("arxiv.org/pdf/2301.12345")));
    }

    #[test]
    fn plos_article_alternate() {
        let alts = url_alternatives(
            "https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0157508",
        );
        assert!(alts.iter().any(|u| u.contains("/file?id=") && u.contains("type=printable")));
    }

    #[test]
    fn detects_pdf_and_html() {
        assert!(is_pdf_bytes(b"%PDF-1.4\n"));
        assert!(looks_like_html(b"<!DOCTYPE html><html>"));
        assert!(!looks_like_html(b"%PDF-1.4"));
    }
}
