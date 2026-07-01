//! Sci-Hub PDF resolver — opt-in fallback when legal OA paths fail.
//!
//! Enabled via setting `pdf.scihub_enabled`. Mirrors configurable via `pdf.scihub_mirrors`
//! (comma-separated, default: sci-hub.se, sci-hub.st, sci-hub.ru).

use anyhow::{Context, Result};

pub const SETTING_ENABLED: &str = "pdf.scihub_enabled";
pub const SETTING_MIRRORS: &str = "pdf.scihub_mirrors";

const DEFAULT_MIRRORS: &[&str] = &[
    "https://sci-hub.se/",
    "https://sci-hub.st/",
    "https://sci-hub.ru/",
];

/// Default mirror list when none configured in settings.
pub fn default_mirrors() -> Vec<String> {
    DEFAULT_MIRRORS.iter().map(|s| (*s).to_string()).collect()
}

pub fn parse_mirrors_setting(raw: Option<&str>) -> Vec<String> {
    raw.map(|s| {
        s.split(',')
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(normalize_mirror)
            .collect()
    })
    .filter(|v: &Vec<String>| !v.is_empty())
    .unwrap_or_else(default_mirrors)
}

fn normalize_mirror(m: &str) -> String {
    let m = m.trim();
    let with_scheme = if m.starts_with("http://") || m.starts_with("https://") {
        m.to_string()
    } else {
        format!("https://{m}")
    };
    if with_scheme.ends_with('/') {
        with_scheme
    } else {
        format!("{with_scheme}/")
    }
}

pub fn normalize_doi(doi: &str) -> String {
    doi.trim()
        .strip_prefix("https://doi.org/")
        .or_else(|| doi.strip_prefix("http://doi.org/"))
        .or_else(|| doi.strip_prefix("doi:"))
        .unwrap_or(doi.trim())
        .to_string()
}

/// Try Sci-Hub mirrors for a DOI, then optionally a keyword/title query.
pub async fn fetch_pdf(
    client: &reqwest::Client,
    mirrors: &[String],
    doi: Option<&str>,
    search_query: Option<&str>,
) -> Result<(Vec<u8>, String)> {
    let mut last_err: Option<anyhow::Error> = None;

    if let Some(d) = doi.filter(|s| !s.is_empty()) {
        let bare = normalize_doi(d);
        for mirror in mirrors {
            match fetch_by_doi(client, mirror, &bare).await {
                Ok(r) => return Ok(r),
                Err(e) => last_err = Some(e),
            }
        }
    }

    if let Some(q) = search_query.filter(|s| !s.is_empty()) {
        for mirror in mirrors {
            match fetch_by_query(client, mirror, q).await {
                Ok(r) => return Ok(r),
                Err(e) => last_err = Some(e),
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("Sci-Hub: no DOI or search query provided")))
}

async fn fetch_by_doi(
    client: &reqwest::Client,
    mirror: &str,
    doi: &str,
) -> Result<(Vec<u8>, String)> {
    let get_url = format!("{}{doi}", mirror.trim_end_matches('/'));
    if let Ok(r) = try_resolve_page(client, mirror, &get_url).await {
        return Ok(r);
    }

    let post_url = mirror.to_string();
    try_post_request(client, mirror, &post_url, doi).await
}

async fn fetch_by_query(
    client: &reqwest::Client,
    mirror: &str,
    query: &str,
) -> Result<(Vec<u8>, String)> {
    try_post_request(client, mirror, mirror, query).await
}

async fn try_post_request(
    client: &reqwest::Client,
    mirror: &str,
    post_url: &str,
    request: &str,
) -> Result<(Vec<u8>, String)> {
    let resp = client
        .post(post_url)
        .header("User-Agent", super::http_util::USER_AGENT)
        .header("Accept", "text/html,application/pdf,*/*")
        .form(&[("request", request), ("sci-hub-plugin-check", "")])
        .send()
        .await
        .with_context(|| format!("Sci-Hub POST failed: {post_url}"))?;

    let final_url = resp.url().to_string();
    let status = resp.status();
    let bytes = resp.bytes().await?.to_vec();

    if !status.is_success() {
        anyhow::bail!("Sci-Hub HTTP {status} from {final_url}");
    }

    resolve_response(client, mirror, &final_url, &bytes).await
}

async fn try_resolve_page(
    client: &reqwest::Client,
    mirror: &str,
    page_url: &str,
) -> Result<(Vec<u8>, String)> {
    let resp = client
        .get(page_url)
        .header("User-Agent", super::http_util::USER_AGENT)
        .header("Accept", "text/html,application/pdf,*/*")
        .send()
        .await
        .with_context(|| format!("Sci-Hub GET failed: {page_url}"))?;

    let final_url = resp.url().to_string();
    let status = resp.status();
    let bytes = resp.bytes().await?.to_vec();

    if !status.is_success() {
        anyhow::bail!("Sci-Hub HTTP {status} from {final_url}");
    }

    resolve_response(client, mirror, &final_url, &bytes).await
}

async fn resolve_response(
    client: &reqwest::Client,
    mirror: &str,
    page_url: &str,
    bytes: &[u8],
) -> Result<(Vec<u8>, String)> {
    if crate::rag::pdf::is_pdf_bytes(bytes) {
        return Ok((bytes.to_vec(), page_url.to_string()));
    }

    if !crate::rag::pdf::looks_like_html(bytes) {
        anyhow::bail!("Sci-Hub response is neither PDF nor HTML from {page_url}");
    }

    let html = String::from_utf8_lossy(bytes);
    if looks_like_not_found(&html) {
        anyhow::bail!("Sci-Hub: article not found");
    }

    let pdf_url = extract_pdf_url_from_html(&html, mirror, page_url)
        .ok_or_else(|| anyhow::anyhow!("Sci-Hub: no PDF link in page {page_url}"))?;

    download_pdf(client, &pdf_url).await
}

async fn download_pdf(client: &reqwest::Client, url: &str) -> Result<(Vec<u8>, String)> {
    let resp = client
        .get(url)
        .header("User-Agent", super::http_util::USER_AGENT)
        .header("Accept", "application/pdf,application/octet-stream,*/*")
        .send()
        .await
        .with_context(|| format!("Sci-Hub PDF download failed: {url}"))?;

    let final_url = resp.url().to_string();
    if !resp.status().is_success() {
        anyhow::bail!("Sci-Hub PDF HTTP {} from {url}", resp.status());
    }

    let bytes = resp.bytes().await?.to_vec();
    if !crate::rag::pdf::is_pdf_bytes(&bytes) {
        anyhow::bail!("Sci-Hub: response from {final_url} is not a PDF");
    }

    Ok((bytes, final_url))
}

fn looks_like_not_found(html: &str) -> bool {
    let lower = html.to_lowercase();
    lower.contains("article not found")
        || lower.contains("could not find")
        || lower.contains("entrez votre")
            && lower.contains("doi")
        || (lower.contains("not found") && lower.contains("sci-hub"))
}

/// Extract direct PDF URL from Sci-Hub HTML (iframe/embed/button patterns).
pub fn extract_pdf_url_from_html(html: &str, mirror: &str, page_url: &str) -> Option<String> {
    for pattern in [
        r#"id="pdf""#,
        r#"id='pdf'"#,
        r#"id="article""#,
        r#"type="application/pdf""#,
        r#"embed"#,
    ] {
        if let Some(src) = find_src_near(html, pattern) {
            if let Some(resolved) = resolve_url(mirror, page_url, &src) {
                if looks_like_pdf_url(&resolved) {
                    return Some(resolved);
                }
            }
        }
    }

    if let Some(url) = find_onclick_pdf(html) {
        if let Some(resolved) = resolve_url(mirror, page_url, &url) {
            return Some(resolved);
        }
    }

    // Last resort: first .pdf href in page
    find_pdf_href(html).and_then(|href| resolve_url(mirror, page_url, &href))
}

fn looks_like_pdf_url(url: &str) -> bool {
    let u = url.to_lowercase();
    u.contains(".pdf")
        || u.contains("/downloads/")
        || u.contains("/tree/")
        || u.contains("/uptodate/")
        || u.contains("type=printable")
}

fn find_src_near(html: &str, needle: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let pos = lower.find(&needle.to_lowercase())?;
    let end = (pos + 800).min(html.len());
    extract_attr(&html[pos..end], "src")
        .or_else(|| extract_attr(&html[pos..end], "data-src"))
}

fn extract_attr(fragment: &str, attr: &str) -> Option<String> {
    let needle = format!("{attr}=");
    let lower = fragment.to_lowercase();
    let pos = lower.find(&needle)?;
    let rest = &fragment[pos + attr.len() + 1..];
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let end = rest[1..].find(quote)?;
    let val = rest[1..1 + end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

fn find_onclick_pdf(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let pos = lower.find("onclick")?;
    let slice = &html[pos..(pos + 500).min(html.len())];
    for token in ["location.href=", "window.location="] {
        if let Some(p) = slice.to_lowercase().find(token) {
            let rest = &slice[p + token.len()..];
            let quote = rest.chars().next()?;
            if quote == '"' || quote == '\'' {
                let end = rest[1..].find(quote)?;
                let url = rest[1..1 + end].trim();
                if url.contains(".pdf") || url.contains("/downloads/") {
                    return Some(url.to_string());
                }
            }
        }
    }
    None
}

fn find_pdf_href(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let mut start = 0;
    while let Some(rel) = lower[start..].find("href=") {
        let pos = start + rel;
        let end = (pos + 300).min(html.len());
        if let Some(href) = extract_attr(&html[pos..end], "href") {
            if href.to_lowercase().ends_with(".pdf") || href.contains("/downloads/") {
                return Some(href);
            }
        }
        start = pos + 5;
    }
    None
}

fn resolve_url(mirror: &str, page_url: &str, src: &str) -> Option<String> {
    let src = src.trim().split('#').next()?.trim();
    if src.is_empty() {
        return None;
    }

    if src.starts_with("http://") || src.starts_with("https://") {
        return Some(src.to_string());
    }

    if src.starts_with("//") {
        return Some(format!("https:{src}"));
    }

    let origin = mirror_origin(mirror).or_else(|| mirror_origin(page_url))?;

    if src.starts_with('/') {
        return Some(format!("{origin}{src}"));
    }

    Some(format!("{origin}/{src}"))
}

fn mirror_origin(url: &str) -> Option<String> {
    let url = url.trim();
    let scheme_end = url.find("://")?;
    let scheme = &url[..scheme_end + 3];
    let rest = &url[scheme_end + 3..];
    let host_end = rest.find('/').unwrap_or(rest.len());
    let host = &rest[..host_end];
    if host.is_empty() {
        None
    } else {
        Some(format!("{scheme}{host}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_iframe_pdf_src() {
        let html = r#"<iframe id="pdf" src="https://sci-hub.se/downloads/test.pdf"></iframe>"#;
        let url = extract_pdf_url_from_html(html, "https://sci-hub.se/", "https://sci-hub.se/10.1/x")
            .unwrap();
        assert!(url.contains("test.pdf"));
    }

    #[test]
    fn resolves_protocol_relative_src() {
        let html = r#"<embed id="pdf" src="//sci-hub.se/tree/test.pdf">"#;
        let url = extract_pdf_url_from_html(html, "https://sci-hub.se/", "https://sci-hub.se/")
            .unwrap();
        assert!(url.starts_with("https://"));
        assert!(url.contains("test.pdf"));
    }

    #[test]
    fn resolves_root_relative_src() {
        let html = r#"<iframe id="pdf" src="/downloads/abc/paper.pdf"></iframe>"#;
        let url = extract_pdf_url_from_html(html, "https://sci-hub.st/", "https://sci-hub.st/x")
            .unwrap();
        assert_eq!(url, "https://sci-hub.st/downloads/abc/paper.pdf");
    }

    #[test]
    fn normalize_doi_strips_prefix() {
        assert_eq!(
            normalize_doi("https://doi.org/10.1038/nature12373"),
            "10.1038/nature12373"
        );
    }
}
