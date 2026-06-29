use archivist_core::ArchivistError;
use std::path::Path;

const CHUNK_SIZE: usize = 1000;
const OVERLAP: usize = 150;

/// Extracts plain text from a PDF file.
/// Runs synchronous extraction on a blocking thread so it doesn't stall the async runtime.
pub async fn extract_text(path: &Path) -> Result<String, ArchivistError> {
    let path_owned = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        pdf_extract::extract_text(&path_owned)
            .map_err(|e| ArchivistError::Other(format!("pdf-extract: {}", e)))
    })
    .await
    .map_err(|e| ArchivistError::Other(format!("spawn_blocking join: {}", e)))?
}

/// Splits text into overlapping character-based chunks.
/// Returns an empty vec for empty input.
pub fn chunk_text(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() {
        return vec![];
    }

    // Collapse whitespace so chunk boundaries are predictable
    let normalized: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = normalized.chars().collect();

    let mut chunks = Vec::new();
    let mut start = 0usize;

    while start < chars.len() {
        let end = (start + CHUNK_SIZE).min(chars.len());
        let chunk: String = chars[start..end].iter().collect();
        let chunk = chunk.trim().to_string();
        if !chunk.is_empty() {
            chunks.push(chunk);
        }
        if end == chars.len() {
            break;
        }
        start += CHUNK_SIZE - OVERLAP;
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_returns_empty() {
        assert!(chunk_text("   ").is_empty());
    }

    #[test]
    fn short_text_is_single_chunk() {
        let chunks = chunk_text("hello world");
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0], "hello world");
    }

    #[test]
    fn long_text_produces_overlapping_chunks() {
        let text = "a ".repeat(600); // 1200 chars
        let chunks = chunk_text(&text);
        assert!(chunks.len() >= 2);
    }
}
