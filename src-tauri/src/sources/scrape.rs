/// Extract academic metadata from publisher landing-page HTML (legal OA paths).
pub fn extract_citation_meta(html: &str) -> CitationMeta {
    CitationMeta {
        pdf_url: find_meta_content(html, "citation_pdf_url")
            .or_else(|| find_meta_property(html, "og:url").filter(|u| u.ends_with(".pdf"))),
        doi: find_meta_content(html, "citation_doi")
            .or_else(|| find_doi_in_text(html)),
    }
}

#[derive(Debug, Default)]
pub struct CitationMeta {
    pub pdf_url: Option<String>,
    pub doi: Option<String>,
}

fn find_meta_content(html: &str, name: &str) -> Option<String> {
    let needle = format!("name=\"{name}\"");
    let lower = html.to_lowercase();
    let pos = lower.find(&needle.to_lowercase())?;
    let end = (pos + 400).min(html.len());
    let slice = &html[pos..end];
    extract_content_attr(slice)
}

fn find_meta_property(html: &str, property: &str) -> Option<String> {
    let needle = format!("property=\"{property}\"");
    let lower = html.to_lowercase();
    let pos = lower.find(&needle.to_lowercase())?;
    let end = (pos + 400).min(html.len());
    let slice = &html[pos..end];
    extract_content_attr(slice)
}

fn extract_content_attr(fragment: &str) -> Option<String> {
    let lower = fragment.to_lowercase();
    let cpos = lower.find("content=")?;
    let rest = &fragment[cpos + 8..];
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

fn find_doi_in_text(html: &str) -> Option<String> {
    // Best-effort DOI pattern in page text
    for cap in html.match_indices("10.") {
        let slice = &html[cap.0..cap.0.min(html.len()).saturating_add(80)];
        let token: String = slice
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '/' || *c == '-' || *c == '_')
            .collect();
        if token.len() > 9 && token.contains('/') {
            return Some(token);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_citation_pdf_url() {
        let html = r#"<meta name="citation_pdf_url" content="https://example.com/paper.pdf">"#;
        let meta = extract_citation_meta(html);
        assert_eq!(
            meta.pdf_url.as_deref(),
            Some("https://example.com/paper.pdf")
        );
    }
}
