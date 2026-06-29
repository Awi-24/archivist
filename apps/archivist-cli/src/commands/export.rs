use anyhow::Result;
use archivist_core::ScreeningState;
use archivist_pipeline::{audit_to_csv, prisma_flow, prisma_mermaid, to_bib, to_csv, to_ris};
use clap::Subcommand;
use sqlx::SqlitePool;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum ExportAction {
    /// Export included studies as RIS (Zotero, EndNote, Mendeley).
    Ris {
        #[arg(long, short = 'r')]
        review_id: String,

        /// Output file (default: stdout).
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,

        /// Export all records instead of only Included ones.
        #[arg(long)]
        all: bool,
    },

    /// Export included studies as BibTeX (LaTeX).
    Bib {
        #[arg(long, short = 'r')]
        review_id: String,

        #[arg(long, short = 'o')]
        output: Option<PathBuf>,

        #[arg(long)]
        all: bool,
    },

    /// Export records as CSV (all fields).
    Csv {
        #[arg(long, short = 'r')]
        review_id: String,

        #[arg(long, short = 'o')]
        output: Option<PathBuf>,

        #[arg(long)]
        all: bool,
    },

    /// Export the AI screening audit log as CSV.
    Audit {
        #[arg(long, short = 'r')]
        review_id: String,

        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
    },

    /// Print a PRISMA 2020 flow diagram with record counts.
    Prisma {
        #[arg(long, short = 'r')]
        review_id: String,

        /// Output as Mermaid syntax instead of ASCII art.
        #[arg(long)]
        mermaid: bool,
    },
}

pub async fn run(action: ExportAction, pool: &SqlitePool) -> Result<()> {
    match action {
        ExportAction::Ris { review_id, output, all } => {
            let (review, records) = fetch_records(&review_id, pool, all).await?;
            let content = to_ris(&records);
            write_output(output.as_deref(), &content, &format!("{}.ris", review.title))?;
        }

        ExportAction::Bib { review_id, output, all } => {
            let (review, records) = fetch_records(&review_id, pool, all).await?;
            let content = to_bib(&records);
            write_output(output.as_deref(), &content, &format!("{}.bib", review.title))?;
        }

        ExportAction::Csv { review_id, output, all } => {
            let (review, records) = fetch_records(&review_id, pool, all).await?;
            let content = to_csv(&records);
            write_output(output.as_deref(), &content, &format!("{}.csv", review.title))?;
        }

        ExportAction::Audit { review_id, output } => {
            let rid = parse_uuid(&review_id)?;
            let events = archivist_storage::get_screening_events(pool, rid).await?;
            let content = audit_to_csv(&events);
            write_output(output.as_deref(), &content, "audit.csv")?;
            if output.is_none() {
                return Ok(());
            }
            eprintln!("{} screening events exported.", events.len());
        }

        ExportAction::Prisma { review_id, mermaid } => {
            let rid = parse_uuid(&review_id)?;
            let review = archivist_storage::get_review(pool, rid)
                .await?
                .ok_or_else(|| anyhow::anyhow!("Review not found: {}", review_id))?;
            let counts = archivist_storage::count_records_by_state(pool, rid).await?;

            println!("PRISMA Flow — {}\n", review.title);

            if mermaid {
                println!("{}", prisma_mermaid(&counts));
            } else {
                println!("{}", prisma_flow(&counts));
            }
        }
    }

    Ok(())
}

// ── Helpers ───────────────────────────────────────────────────────────────────

async fn fetch_records(
    review_id: &str,
    pool: &SqlitePool,
    all: bool,
) -> Result<(archivist_core::Review, Vec<archivist_core::types::Record>)> {
    let rid = parse_uuid(review_id)?;
    let review = archivist_storage::get_review(pool, rid)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Review not found: {}", review_id))?;

    let records = if all {
        // Fetch every state and concatenate
        let mut all_records = Vec::new();
        for state in [
            ScreeningState::Identified,
            ScreeningState::TitleInclude,
            ScreeningState::TitleUncertain,
            ScreeningState::AbstractInclude,
            ScreeningState::AbstractUncertain,
            ScreeningState::FulltextFetched,
            ScreeningState::Included,
            ScreeningState::Excluded,
        ] {
            let mut recs = archivist_storage::get_records_by_state(pool, rid, state.as_str()).await?;
            all_records.append(&mut recs);
        }
        all_records
    } else {
        archivist_storage::get_records_by_state(pool, rid, ScreeningState::Included.as_str()).await?
    };

    Ok((review, records))
}

fn write_output(path: Option<&std::path::Path>, content: &str, default_name: &str) -> Result<()> {
    match path {
        Some(p) => {
            std::fs::write(p, content)?;
            eprintln!("Written to {}", p.display());
        }
        None if content.len() > 50_000 => {
            // Large output: warn user to specify --output
            eprintln!(
                "Output is large ({} bytes). Use --output <file> to write to disk.\n\
                 Showing first 100 lines:\n",
                content.len()
            );
            for line in content.lines().take(100) {
                println!("{}", line);
            }
        }
        None => print!("{}", content),
    }
    let _ = default_name;
    Ok(())
}

fn parse_uuid(s: &str) -> Result<uuid::Uuid> {
    uuid::Uuid::parse_str(s).map_err(|_| anyhow::anyhow!("'{}' is not a valid UUID", s))
}
