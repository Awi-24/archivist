use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

mod commands;

#[derive(Parser)]
#[command(
    name = "archivist",
    about = "AI-assisted PRISMA systematic literature review",
    version
)]
struct Cli {
    /// Path to the SQLite database file.
    #[arg(long, default_value = "archivist.db", env = "ARCHIVIST_DB")]
    db: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage review protocols.
    Review {
        #[command(subcommand)]
        action: commands::review::ReviewAction,
    },
    /// Search literature sources and collect records.
    Search {
        #[command(subcommand)]
        action: commands::search::SearchAction,
    },
    /// Export results (RIS, BibTeX, CSV) and PRISMA flow diagram.
    Export {
        #[command(subcommand)]
        action: commands::export::ExportAction,
    },
    /// Download Open Access PDFs and index them for RAG.
    Fetch {
        #[command(subcommand)]
        action: commands::fetch::FetchAction,
    },
    /// AI-powered PRISMA screening (T1 title, T2 abstract, T3 full-text RAG).
    Screen {
        #[command(subcommand)]
        action: commands::screen::ScreenAction,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .init();

    let cli = Cli::parse();
    let pool = archivist_storage::connect(&cli.db).await?;

    match cli.command {
        Commands::Review  { action } => commands::review::run(action, &pool).await?,
        Commands::Search  { action } => commands::search::run(action, &pool).await?,
        Commands::Fetch   { action } => commands::fetch::run(action, &pool).await?,
        Commands::Screen  { action } => commands::screen::run(action, &pool).await?,
        Commands::Export  { action } => commands::export::run(action, &pool).await?,
    }

    Ok(())
}
