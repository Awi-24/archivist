/// Parent/child chunking for scientific PDFs.
///
/// Parents group paragraphs (~2500 chars) for LLM context.
/// Children are smaller overlapping slices (~800 chars) used for embedding search.
pub struct ChunkRecord {
    pub chunk_idx: i64,
    pub parent_idx: i64,
    pub child_text: String,
    pub parent_text: String,
}

pub struct ChunkingConfig {
    pub parent_max_chars: usize,
    pub child_chunk_size: usize,
    pub child_overlap: usize,
}

impl Default for ChunkingConfig {
    fn default() -> Self {
        Self {
            parent_max_chars: 2500,
            child_chunk_size: 800,
            child_overlap: 150,
        }
    }
}

pub fn build_chunks(full_text: &str, config: &ChunkingConfig) -> Vec<ChunkRecord> {
    let parents = group_paragraphs_into_parents(full_text, config.parent_max_chars);
    let mut records = Vec::new();
    let mut chunk_idx = 0i64;

    for (parent_idx, parent_text) in parents.into_iter().enumerate() {
        let children = split_child_chunks(
            &parent_text,
            config.child_chunk_size,
            config.child_overlap,
        );
        for child_text in children {
            records.push(ChunkRecord {
                chunk_idx,
                parent_idx: parent_idx as i64,
                child_text,
                parent_text: parent_text.clone(),
            });
            chunk_idx += 1;
        }
    }

    records
}

fn split_paragraphs(text: &str) -> Vec<String> {
    let normalized = text.replace("\r\n", "\n");
    normalized
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

fn group_paragraphs_into_parents(text: &str, parent_max: usize) -> Vec<String> {
    let paragraphs = split_paragraphs(text);
    if paragraphs.is_empty() {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return vec![];
        }
        return vec![trimmed.to_string()];
    }

    let mut parents = Vec::new();
    let mut current = String::new();

    for para in paragraphs {
        let addition = if current.is_empty() {
            para.clone()
        } else {
            format!("{current}\n\n{para}")
        };

        if addition.chars().count() > parent_max && !current.is_empty() {
            parents.push(current);
            current = para;
        } else if addition.chars().count() > parent_max {
            // Single huge paragraph — split by char windows
            for window in char_windows(&para, parent_max, parent_max / 5) {
                parents.push(window);
            }
            current = String::new();
        } else {
            current = addition;
        }
    }

    if !current.is_empty() {
        parents.push(current);
    }

    parents
}

fn split_child_chunks(text: &str, chunk_size: usize, overlap: usize) -> Vec<String> {
    let char_count = text.chars().count();
    if char_count <= chunk_size {
        return vec![text.to_string()];
    }
    char_windows(text, chunk_size, overlap)
}

fn char_windows(text: &str, size: usize, overlap: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let total = chars.len();
    if total == 0 {
        return vec![];
    }
    let mut chunks = Vec::new();
    let mut start = 0usize;
    let step = size.saturating_sub(overlap).max(1);

    while start < total {
        let end = (start + size).min(total);
        chunks.push(chars[start..end].iter().collect());
        if end == total {
            break;
        }
        start += step;
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_paragraph_produces_one_parent() {
        let text = "Short abstract about mindfulness RCT.";
        let chunks = build_chunks(text, &ChunkingConfig::default());
        assert!(!chunks.is_empty());
        assert_eq!(chunks[0].parent_idx, 0);
        assert_eq!(chunks[0].child_text, chunks[0].parent_text);
    }

    #[test]
    fn multiple_paragraphs_grouped_into_parents() {
        let para = "Word ".repeat(200); // ~1000 chars
        let text = format!("{para}\n\n{para}\n\n{para}");
        let config = ChunkingConfig {
            parent_max_chars: 1500,
            child_chunk_size: 400,
            child_overlap: 50,
        };
        let chunks = build_chunks(&text, &config);
        assert!(chunks.len() > 1);
        // Same parent_idx shares parent_text
        let p0: Vec<_> = chunks.iter().filter(|c| c.parent_idx == 0).collect();
        assert!(!p0.is_empty());
        for c in &p0 {
            assert_eq!(c.parent_text, p0[0].parent_text);
        }
    }
}
