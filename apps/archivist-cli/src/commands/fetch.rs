use anyhow::Result;
use archivist_pipeline::{fetch_pdfs, index_pdfs, FetchReport, IndexReport};
use archivist_rag::{OllamaEmbedder, OpenAiCompatEmbedder};
use clap::{Subcommand, ValueEnum};
use sqlx::SqlitePool;
use std::{path::PathBuf, time::Instant};

#[derive(Clone, ValueEnum)]
pub enum EmbedApi {
    Ollama,
    Openai,
}

#[derive(Subcommand)]
pub enum FetchAction {
    /// Download Open Access PDFs for AbstractInclude/AbstractUncertain records via Unpaywall.
    Pdfs {
        #[arg(long, short = 'r')]
        review_id: String,

        /// Email for Unpaywall polite pool (required; never hardcoded).
        #[arg(long, env = "ARCHIVIST_EMAIL")]
        email: String,

        /// Directory where PDFs will be saved.
        #[arg(long, default_value = "pdfs")]
        pdf_dir: PathBuf,
    },

    /// Extract text from downloaded PDFs, embed chunks, and store for RAG.
    Index {
        #[arg(long, short = 'r')]
        review_id: String,

        #[arg(long, default_value = "nomic-embed-text")]
        embed_model: String,

        #[arg(long, default_value = "http://localhost:11434", env = "LLM_URL")]
        url: String,

        /// API style for the embedding model.
        #[arg(long, value_enum, default_value = "ollama")]
        embed_provider: EmbedApi,
    },
}

pub async fn run(action: FetchAction, pool: &SqlitePool) -> Result<()> {
    match action {
        FetchAction::Pdfs { review_id, email, pdf_dir } => {
            let review = get_review(&review_id, pool).await?;

            println!("Fetching Open Access PDFs — review: {}", review.title);
            println!("PDF directory : {}", pdf_dir.display());
            println!();

            let start = Instant::now();
            let report = fetch_pdfs(pool, &review, &email, &pdf_dir, |i, total, title, status| {
                println!("[{:>4}/{:<4}] {:.<62}  {}", i, total, truncate(title, 60), status);
            })
            .await?;

            print_fetch_report(&report, start.elapsed());
        }

        FetchAction::Index { review_id, embed_model, url, embed_provider } => {
            let review = get_review(&review_id, pool).await?;

            println!("Indexing PDFs — review: {}", review.title);
            println!("Embed model   : {}", embed_model);
            println!();

            let start = Instant::now();
            let report = match embed_provider {
                EmbedApi::Openai => {
                    let embedder = OpenAiCompatEmbedder::new(&url, &embed_model);
                    index_pdfs(pool, &review, &embedder, |i, total, path, status| {
                        println!("[{:>4}/{:<4}] {:.<50}  {}", i, total, truncate(path, 48), status);
                    })
                    .await?
                }
                EmbedApi::Ollama => {
                    let embedder = OllamaEmbedder::new(&url, &embed_model);
                    index_pdfs(pool, &review, &embedder, |i, total, path, status| {
                        println!("[{:>4}/{:<4}] {:.<50}  {}", i, total, truncate(path, 48), status);
                    })
                    .await?
                }
            };

            print_index_report(&report, start.elapsed());
        }
    }

    Ok(())
}

async fn get_review(review_id: &str, pool: &SqlitePool) -> Result<archivist_core::Review> {
    let rid = uuid::Uuid::parse_str(review_id)
        .map_err(|_| anyhow::anyhow!("'{}' is not a valid UUID", review_id))?;
    archivist_storage::get_review(pool, rid)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Review not found: {}", review_id))
}

fn print_fetch_report(r: &FetchReport, elapsed: std::time::Duration) {
    println!();
    println!("Done in {:.1}s", elapsed.as_secs_f64());
    println!("  Total         : {:>5}", r.total);
    println!("  Downloaded    : {:>5}", r.downloaded);
    println!("  Closed access : {:>5}  (acquire manually)", r.closed_access);
    println!("  No DOI        : {:>5}", r.no_doi);
    if r.failed > 0 {
        println!("  Failed        : {:>5}  (check stderr)", r.failed);
    }
}

fn print_index_report(r: &IndexReport, elapsed: std::time::Duration) {
    println!();
    println!("Done in {:.1}s", elapsed.as_secs_f64());
    println!("  PDFs indexed  : {:>5}", r.indexed);
    println!("  Total chunks  : {:>5}", r.chunks_created);
    if r.extraction_failed > 0 {
        println!("  Extract fail  : {:>5}  (scanned/encrypted PDFs)", r.extraction_failed);
    }
    if r.embedding_failed > 0 {
        println!("  Embed fail    : {:>5}  (some chunks lack embeddings)", r.embedding_failed);
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max { s.to_string() } else { format!("{}…", &s[..max.saturating_sub(1)]) }
}
