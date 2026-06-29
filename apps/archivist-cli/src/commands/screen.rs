use anyhow::Result;
use archivist_core::traits::LlmProvider;
use archivist_llm::{OllamaProvider, OpenAiCompatProvider};
use archivist_pipeline::{screen_abstracts, screen_fulltext, screen_titles};
use archivist_rag::{OllamaEmbedder, OpenAiCompatEmbedder};
use clap::{Subcommand, ValueEnum};
use sqlx::SqlitePool;
use std::time::Instant;

#[derive(Clone, ValueEnum)]
pub enum ApiStyle {
    /// Ollama API (http://localhost:11434)
    Ollama,
    /// OpenAI-compatible API (LM Studio, OpenAI, etc.)
    Openai,
}

fn make_provider(url: &str, model: &str, api: &ApiStyle) -> Box<dyn LlmProvider> {
    match api {
        ApiStyle::Ollama  => Box::new(OllamaProvider::new(url, model)),
        ApiStyle::Openai  => Box::new(OpenAiCompatProvider::new(url, "", model)),
    }
}

#[derive(Subcommand)]
pub enum ScreenAction {
    /// T1: screen records by title using a local LLM.
    Title {
        #[arg(long, short = 'r')]
        review_id: String,

        #[arg(long, default_value = "gemma3:4b")]
        model: String,

        #[arg(long, default_value = "http://localhost:11434", env = "LLM_URL")]
        url: String,

        /// API style: ollama (default) or openai (LM Studio, OpenAI).
        #[arg(long, value_enum, default_value = "ollama")]
        provider: ApiStyle,
    },

    /// T2: screen records by abstract (processes TitleInclude + TitleUncertain).
    Abstract {
        #[arg(long, short = 'r')]
        review_id: String,

        #[arg(long, default_value = "gemma3:12b")]
        model: String,

        #[arg(long, default_value = "http://localhost:11434", env = "LLM_URL")]
        url: String,

        #[arg(long, value_enum, default_value = "ollama")]
        provider: ApiStyle,
    },

    /// T3: RAG-assisted full-text screening (processes FulltextFetched records).
    Fulltext {
        #[arg(long, short = 'r')]
        review_id: String,

        #[arg(long, default_value = "gemma3:12b")]
        model: String,

        #[arg(long, default_value = "nomic-embed-text")]
        embed_model: String,

        #[arg(long, default_value = "http://localhost:11434", env = "LLM_URL")]
        url: String,

        #[arg(long, value_enum, default_value = "ollama")]
        provider: ApiStyle,

        /// API style for the embedding model (may differ from the LLM).
        #[arg(long, value_enum, default_value = "ollama")]
        embed_provider: ApiStyle,
    },
}

pub async fn run(action: ScreenAction, pool: &SqlitePool) -> Result<()> {
    match action {
        ScreenAction::Title { review_id, model, url, provider } => {
            let review = get_review(&review_id, pool).await?;
            let p = make_provider(&url, &model, &provider);
            println!("T1 title screening — model: {}  api: {:?}", model, matches!(provider, ApiStyle::Openai).then_some("openai").unwrap_or("ollama"));
            println!("Review : {}", review.title);
            println!();
            let start = Instant::now();
            let report = screen_titles(pool, &review, p.as_ref(), |i, total, title, label| {
                println!("[{:>4}/{:<4}] {:<62}  → {}", i, total, truncate(title, 60), label);
            })
            .await?;
            print_report(&report, start.elapsed());
        }

        ScreenAction::Abstract { review_id, model, url, provider } => {
            let review = get_review(&review_id, pool).await?;
            let p = make_provider(&url, &model, &provider);
            println!("T2 abstract screening — model: {}", model);
            println!("Review : {}", review.title);
            println!();
            let start = Instant::now();
            let report = screen_abstracts(pool, &review, p.as_ref(), |i, total, title, label| {
                println!("[{:>4}/{:<4}] {:<62}  → {}", i, total, truncate(title, 60), label);
            })
            .await?;
            print_report(&report, start.elapsed());
        }

        ScreenAction::Fulltext { review_id, model, embed_model, url, provider, embed_provider } => {
            let review = get_review(&review_id, pool).await?;
            let p = make_provider(&url, &model, &provider);

            println!("T3 full-text screening — model: {}  embed: {}", model, embed_model);
            println!("Review : {}", review.title);
            println!();

            let start = Instant::now();
            let report = match embed_provider {
                ApiStyle::Openai => {
                    let embedder = OpenAiCompatEmbedder::new(&url, &embed_model);
                    screen_fulltext(pool, &review, p.as_ref(), &embedder, |i, total, title, label| {
                        println!("[{:>4}/{:<4}] {:<62}  → {}", i, total, truncate(title, 60), label);
                    })
                    .await?
                }
                ApiStyle::Ollama => {
                    let embedder = OllamaEmbedder::new(&url, &embed_model);
                    screen_fulltext(pool, &review, p.as_ref(), &embedder, |i, total, title, label| {
                        println!("[{:>4}/{:<4}] {:<62}  → {}", i, total, truncate(title, 60), label);
                    })
                    .await?
                }
            };
            print_report(&report, start.elapsed());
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

fn print_report(report: &archivist_pipeline::ScreeningReport, elapsed: std::time::Duration) {
    println!();
    println!("Done in {:.1}s", elapsed.as_secs_f64());
    println!("  Total     : {:>5}", report.total);
    println!("  Include   : {:>5}", report.included);
    println!("  Uncertain : {:>5}  (proceed to next stage)", report.uncertain);
    println!("  Exclude   : {:>5}", report.excluded);
    if report.errors > 0 {
        println!("  Errors    : {:>5}  (check stderr)", report.errors);
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max.saturating_sub(1)])
    }
}
