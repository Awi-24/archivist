use anyhow::{bail, Result};
use archivist_core::traits::Source;
use archivist_sources::{OpenAlexSource, SemanticScholarSource};
use clap::Subcommand;
use sqlx::SqlitePool;

#[derive(Subcommand)]
pub enum SearchAction {
    /// Run a search query against a literature source and save results.
    Run {
        /// Review to attach results to.
        #[arg(long, short = 'r')]
        review_id: String,

        /// Source to search. Supported: semanticscholar (default), openalex.
        #[arg(long, short = 's', default_value = "semanticscholar")]
        source: String,

        /// Cap the number of results fetched (default: fetch all).
        #[arg(long)]
        limit: Option<usize>,

        /// Contact email for API polite pools.
        /// Required for OpenAlex. Set via ARCHIVIST_EMAIL env var or this flag.
        #[arg(long, env = "ARCHIVIST_EMAIL")]
        email: Option<String>,

        /// The search expression (use quotes for multi-word queries).
        query: String,
    },

    /// Show record counts by screening state for a review.
    Stats {
        #[arg(long, short = 'r')]
        review_id: String,
    },
}

pub async fn run(action: SearchAction, pool: &SqlitePool) -> Result<()> {
    match action {
        SearchAction::Run { review_id, source, limit, email, query } => {
            let rid = uuid::Uuid::parse_str(&review_id)
                .map_err(|_| anyhow::anyhow!("'{}' is not a valid UUID", review_id))?;

            // Verify review exists
            match archivist_storage::get_review(pool, rid).await? {
                None => bail!("Review not found: {}", review_id),
                Some(r) => println!("Review: {}", r.title),
            }

            // Persist the query intent before executing (so it's recorded even on failure)
            let q = archivist_storage::create_query(pool, rid, &source, &query).await?;

            println!("Source  : {}", source);
            println!("Query   : {}", query);
            if let Some(l) = limit {
                println!("Limit   : {}", l);
            }
            println!();

            let records = match source.as_str() {
                "semanticscholar" | "s2" => {
                    let mut src = SemanticScholarSource::new();
                    if let Some(l) = limit {
                        src = src.with_limit(l);
                    }
                    src.search(&q).await?
                }
                "openalex" => {
                    let email = email.unwrap_or_else(|| "anonymous@archivist".to_string());
                    let mut src = OpenAlexSource::new(email);
                    if let Some(l) = limit {
                        src = src.with_limit(l);
                    }
                    src.search(&q).await?
                }
                other => bail!(
                    "Unknown source '{}'. Supported: semanticscholar (default), openalex",
                    other
                ),
            };

            let fetched = records.len() as i64;

            let (inserted, skipped) =
                archivist_storage::save_records(pool, &records).await?;

            archivist_storage::mark_query_done(pool, q.id, fetched).await?;

            println!("Fetched : {}", fetched);
            println!("Saved   : {} new records ({} duplicates skipped)", inserted, skipped);

            // Show updated state distribution
            print_stats(pool, rid).await?;
        }

        SearchAction::Stats { review_id } => {
            let rid = uuid::Uuid::parse_str(&review_id)
                .map_err(|_| anyhow::anyhow!("'{}' is not a valid UUID", review_id))?;
            print_stats(pool, rid).await?;
        }
    }

    Ok(())
}

async fn print_stats(pool: &SqlitePool, review_id: uuid::Uuid) -> Result<()> {
    let counts = archivist_storage::count_records_by_state(pool, review_id).await?;
    if counts.is_empty() {
        println!("\nNo records in this review yet.");
        return Ok(());
    }
    println!("\nState distribution:");
    let total: i64 = counts.iter().map(|(_, c)| c).sum();
    for (state, count) in &counts {
        println!("  {:<20} {:>6}", state, count);
    }
    println!("  {:<20} {:>6}", "TOTAL", total);
    Ok(())
}
