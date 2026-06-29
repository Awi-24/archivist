use anyhow::Result;
use archivist_core::types::NewReview;
use clap::Subcommand;
use sqlx::SqlitePool;

#[derive(Subcommand)]
pub enum ReviewAction {
    /// Create a new review protocol.
    Create {
        /// Short title for the review.
        title: String,
        /// The main research question (e.g. PICO format).
        question: String,
        /// Inclusion criteria, comma-separated.
        #[arg(long, short = 'i', value_delimiter = ',', default_value = "")]
        include: Vec<String>,
        /// Exclusion criteria, comma-separated.
        #[arg(long, short = 'e', value_delimiter = ',', default_value = "")]
        exclude: Vec<String>,
    },

    /// List all review protocols.
    List,

    /// Show details of a specific review.
    Show {
        /// Review UUID.
        id: String,
    },
}

pub async fn run(action: ReviewAction, pool: &SqlitePool) -> Result<()> {
    match action {
        ReviewAction::Create { title, question, include, exclude } => {
            let include = include.into_iter().filter(|s| !s.is_empty()).collect();
            let exclude = exclude.into_iter().filter(|s| !s.is_empty()).collect();

            let review = archivist_storage::create_review(
                pool,
                &NewReview {
                    title,
                    research_question: question,
                    inclusion_criteria: include,
                    exclusion_criteria: exclude,
                },
            )
            .await?;

            println!("Created review {}", review.id);
            println!("  Title    : {}", review.title);
            println!("  Question : {}", review.research_question);
        }

        ReviewAction::List => {
            let reviews = archivist_storage::list_reviews(pool).await?;

            if reviews.is_empty() {
                println!("No reviews yet. Run `archivist review create` to start.");
                return Ok(());
            }

            println!("{:<38}  {:<30}  Created", "ID", "Title");
            println!("{}", "-".repeat(80));
            for r in reviews {
                println!(
                    "{:<38}  {:<30}  {}",
                    r.id,
                    truncate(&r.title, 30),
                    r.created_at.format("%Y-%m-%d %H:%M")
                );
            }
        }

        ReviewAction::Show { id } => {
            let uuid = uuid::Uuid::parse_str(&id)
                .map_err(|_| anyhow::anyhow!("'{}' is not a valid UUID", id))?;

            match archivist_storage::get_review(pool, uuid).await? {
                None => println!("Review not found: {}", id),
                Some(r) => {
                    println!("ID       : {}", r.id);
                    println!("Title    : {}", r.title);
                    println!("Question : {}", r.research_question);
                    println!("Created  : {}", r.created_at.format("%Y-%m-%d %H:%M UTC"));

                    println!("\nInclusion criteria:");
                    for (i, c) in r.inclusion_criteria.iter().enumerate() {
                        println!("  {}. {}", i + 1, c);
                    }

                    println!("\nExclusion criteria:");
                    for (i, c) in r.exclusion_criteria.iter().enumerate() {
                        println!("  {}. {}", i + 1, c);
                    }
                }
            }
        }
    }

    Ok(())
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max - 1])
    }
}
