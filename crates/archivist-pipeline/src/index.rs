use archivist_core::{types::Review, ArchivistError, Embedder};
use archivist_rag::{chunk_text, embedding_to_bytes, extract_text};
use archivist_storage::SqlitePool;
use std::path::Path;

#[derive(Debug, Default, serde::Serialize)]
pub struct IndexReport {
    pub total: usize,
    pub indexed: usize,
    pub extraction_failed: usize,
    pub embedding_failed: usize,
    pub chunks_created: usize,
}

/// Extracts text from downloaded PDFs, chunks it, embeds each chunk via Ollama,
/// and stores the results in `text_chunks`.
///
/// Records must already be in `FulltextFetched` state with a matching row in
/// `pdf_acquisitions` (status = 'downloaded').
pub async fn index_pdfs(
    pool: &SqlitePool,
    review: &Review,
    embedder: &dyn Embedder,
    on_progress: impl Fn(usize, usize, &str, &str) + Send + Sync,
) -> Result<IndexReport, ArchivistError> {
    let downloaded = archivist_storage::get_downloaded_pdfs(pool, review.id).await?;
    let mut report = IndexReport { total: downloaded.len(), ..Default::default() };

    for (i, (record_id, local_path)) in downloaded.iter().enumerate() {
        // ── Extract ────────────────────────────────────────────────────────
        let path = Path::new(local_path);
        let text = match extract_text(path).await {
            Ok(t) => t,
            Err(e) => {
                eprintln!("[index] extract {}: {}", local_path, e);
                on_progress(i + 1, report.total, local_path, "extract failed");
                report.extraction_failed += 1;
                continue;
            }
        };

        let raw_chunks = chunk_text(&text);
        if raw_chunks.is_empty() {
            eprintln!("[index] {} produced no text chunks", local_path);
            on_progress(i + 1, report.total, local_path, "no text");
            report.extraction_failed += 1;
            continue;
        }

        // ── Embed ──────────────────────────────────────────────────────────
        let mut chunks_with_embeddings: Vec<(usize, String, Option<Vec<u8>>)> = Vec::new();
        let mut any_embed_failed = false;

        for (idx, chunk) in raw_chunks.iter().enumerate() {
            match embedder.embed(chunk).await {
                Ok(emb) => {
                    chunks_with_embeddings.push((idx, chunk.clone(), Some(embedding_to_bytes(&emb))));
                }
                Err(e) => {
                    eprintln!("[index] embed chunk {}/{}: {}", idx, record_id, e);
                    chunks_with_embeddings.push((idx, chunk.clone(), None));
                    any_embed_failed = true;
                }
            }
        }

        // ── Store ──────────────────────────────────────────────────────────
        archivist_storage::save_text_chunks(pool, *record_id, &chunks_with_embeddings).await?;

        let chunk_count = chunks_with_embeddings.len();
        report.chunks_created += chunk_count;
        report.indexed += 1;
        if any_embed_failed {
            report.embedding_failed += 1;
        }

        let label = format!("{} chunks", chunk_count);
        on_progress(i + 1, report.total, local_path, &label);
    }

    Ok(report)
}
