use archivist_core::types::Review;

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 { 0.0 } else { dot / (norm_a * norm_b) }
}

/// Ranks `chunks` by cosine similarity to `query_embedding` and returns the top-k.
pub fn top_k_chunks(chunks: &[(String, Vec<f32>)], query_embedding: &[f32], k: usize) -> Vec<String> {
    let mut scored: Vec<(f32, &str)> = chunks
        .iter()
        .map(|(text, emb)| (cosine_similarity(query_embedding, emb), text.as_str()))
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    scored.into_iter().take(k).map(|(_, t)| t.to_string()).collect()
}

/// Builds the text we embed to query the vector store — combines the research
/// question with the inclusion/exclusion criteria so retrieval is criteria-aware.
pub fn rag_query(review: &Review) -> String {
    format!(
        "{} {}",
        review.research_question,
        review.inclusion_criteria.join(" "),
    )
}

pub fn build_fulltext_prompt(review: &Review, chunks: &[String]) -> String {
    let excerpts = chunks
        .iter()
        .enumerate()
        .map(|(i, c)| format!("[Excerpt {}]\n{}", i + 1, c))
        .collect::<Vec<_>>()
        .join("\n\n");

    let inc = review.inclusion_criteria.iter().map(|c| format!("- {}", c)).collect::<Vec<_>>().join("\n");
    let exc = review.exclusion_criteria.iter().map(|c| format!("- {}", c)).collect::<Vec<_>>().join("\n");

    format!(
        "You are a systematic literature review screener following PRISMA methodology.\n\
         Evaluate the article based on the full-text excerpts below.\n\n\
         Research question: {q}\n\n\
         Inclusion criteria:\n{inc}\n\n\
         Exclusion criteria:\n{exc}\n\n\
         --- FULL-TEXT EXCERPTS ---\n\
         {excerpts}\n\
         --- END EXCERPTS ---\n\n\
         Be STRICT: exclude only if the excerpts clearly show the article fails the criteria.\n\
         If in doubt, respond with \"uncertain\" (conservative PRISMA approach keeps potential hits).\n\n\
         Respond ONLY with this JSON object:\n\
         {{\"decision\": \"include\" | \"exclude\" | \"uncertain\", \"rationale\": \"one concise sentence\"}}",
        q = review.research_question,
        inc = inc,
        exc = exc,
        excerpts = excerpts,
    )
}
