use std::collections::{HashMap, HashSet};

use anyhow::Result;

use crate::storage::{models::PdfChunk, queries, DbPool};

use super::embed::{decode, EmbedClient};

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }
    dot / (norm_a * norm_b)
}

pub struct RetrievalConfig {
    /// Number of top child chunks to select before expansion.
    pub top_k: usize,
    /// Include chunk_idx ± radius after top-k selection.
    pub neighbor_radius: i64,
    /// Max characters sent to the LLM after parent deduplication.
    pub max_context_chars: usize,
}

impl Default for RetrievalConfig {
    fn default() -> Self {
        Self {
            top_k: 10,
            neighbor_radius: 1,
            max_context_chars: 12_000,
        }
    }
}

/// Build multiple search queries for systematic-review full-text screening.
/// Build semantic-search queries for full-text screening from the review protocol.
pub fn screening_queries(research_q: &str, inclusion_criteria: &str) -> Vec<String> {
    let mut queries = vec![
        inclusion_criteria.to_string(),
        format!("{inclusion_criteria} Research question: {research_q}"),
        format!("study design methodology eligibility population intervention comparison outcomes {research_q}"),
        format!("inclusion exclusion criteria sample participants {inclusion_criteria}"),
        format!("results findings endpoints effect measures {research_q}"),
    ];
    queries.retain(|q| !q.trim().is_empty());
    queries.sort();
    queries.dedup();
    queries
}

fn parent_text_of(chunk: &PdfChunk) -> &str {
    if !chunk.parent_text.is_empty() {
        &chunk.parent_text
    } else {
        &chunk.text
    }
}

/// Multi-query retrieval with neighbor expansion and parent-level deduplication.
pub async fn retrieve_context(
    db: &DbPool,
    paper_id: &str,
    embed_client: &EmbedClient,
    queries_list: &[String],
    config: &RetrievalConfig,
) -> Result<String> {
    let chunks = queries::get_chunks_by_paper(db, paper_id).await?;
    if chunks.is_empty() {
        return Ok(String::new());
    }

    // Best score per child chunk_idx (max across all query embeddings).
    let mut chunk_scores: HashMap<i64, f32> = HashMap::new();

    for query in queries_list {
        let q_emb = embed_client.embed(query).await?;
        for c in &chunks {
            let Some(emb_bytes) = &c.embedding else { continue };
            let emb = decode(emb_bytes);
            let score = cosine(&q_emb, &emb);
            chunk_scores
                .entry(c.chunk_idx)
                .and_modify(|best| *best = best.max(score))
                .or_insert(score);
        }
    }

    if chunk_scores.is_empty() {
        return Ok(String::new());
    }

    // Top-k child indices by score.
    let mut ranked: Vec<(i64, f32)> = chunk_scores.iter().map(|(k, v)| (*k, *v)).collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut selected_indices: HashSet<i64> = ranked
        .iter()
        .take(config.top_k)
        .map(|(idx, _)| *idx)
        .collect();

    // Neighbor expansion on child indices.
    if config.neighbor_radius > 0 {
        let seeds: Vec<i64> = selected_indices.iter().copied().collect();
        for idx in seeds {
            for d in -config.neighbor_radius..=config.neighbor_radius {
                let neighbor = idx + d;
                if neighbor >= 0 {
                    selected_indices.insert(neighbor);
                }
            }
        }
    }

    let by_idx: HashMap<i64, &PdfChunk> =
        chunks.iter().map(|c| (c.chunk_idx, c)).collect();

    let mut parent_scores: HashMap<i64, (f32, String)> = HashMap::new();

    for idx in selected_indices {
        let Some(chunk) = by_idx.get(&idx) else { continue };
        let score = chunk_scores.get(&idx).copied().unwrap_or(0.0);
        let parent = parent_text_of(chunk).to_string();
        parent_scores
            .entry(chunk.parent_idx)
            .and_modify(|(best, _)| {
                if score > *best {
                    *best = score;
                }
            })
            .or_insert((score, parent));
    }

    let mut parents: Vec<(f32, String)> = parent_scores.into_values().collect();
    parents.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut context = String::new();
    for (i, (_, text)) in parents.iter().enumerate() {
        let section = if parents.len() > 1 {
            format!("[Section {}]\n{text}", i + 1)
        } else {
            text.clone()
        };
        let separator = if context.is_empty() { "" } else { "\n\n---\n\n" };
        let addition = format!("{separator}{section}");
        if context.chars().count() + addition.chars().count() > config.max_context_chars {
            break;
        }
        context.push_str(&addition);
    }

    Ok(context)
}

/// Legacy single-query top-k (returns child chunk texts). Prefer `retrieve_context`.
#[allow(dead_code)]
pub async fn top_k(
    db: &DbPool,
    paper_id: &str,
    query_embedding: &[f32],
    k: usize,
) -> Result<Vec<String>> {
    let chunks = queries::get_chunks_by_paper(db, paper_id).await?;

    let mut scored: Vec<(f32, String)> = chunks
        .iter()
        .filter_map(|c| {
            c.embedding.as_ref().map(|emb_bytes| {
                let emb = decode(emb_bytes);
                let score = cosine(query_embedding, &emb);
                (score, parent_text_of(c).to_string())
            })
        })
        .collect();

    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    Ok(scored.into_iter().take(k).map(|(_, text)| text).collect())
}
