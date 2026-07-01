use tauri::ipc::Channel;

use crate::agent::AgentEvent;
use crate::llm::LlmProvider;
use crate::state::AppState;
use crate::storage::queries;

use super::{complete, send_progress};

pub async fn generate(
    state: &AppState,
    review_id: &str,
    provider: &dyn LlmProvider,
    channel: Option<&Channel<AgentEvent>>,
    tool_call_id: &str,
) -> anyhow::Result<(String, String)> {
    send_progress(channel, tool_call_id, "Loading review data…");

    let review = queries::get_review(&state.db, review_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("review not found"))?;

    let all_papers = queries::get_papers_by_state(&state.db, review_id, None).await?;

    // Count by state
    let count = |state: &str| all_papers.iter().filter(|p| p.screening_state == state).count();
    let excl_phase = |phase: &str| {
        all_papers
            .iter()
            .filter(|p| p.exclusion_phase.as_deref() == Some(phase))
            .count()
    };

    let total = all_papers.len();
    let excl_det = excl_phase("det");
    let after_det = total.saturating_sub(excl_det);
    let excl_title = excl_phase("title");
    let after_title = after_det.saturating_sub(excl_title);
    let excl_abstract = excl_phase("abstract");
    let after_abstract = after_title.saturating_sub(excl_abstract);
    let excl_fulltext = excl_phase("fulltext");
    let n_included = count("included");

    // Included papers
    let included = queries::get_papers_by_state(&state.db, review_id, Some("included")).await?;

    // Per-article summaries via LLM (cap at 20)
    send_progress(
        channel,
        tool_call_id,
        &format!(
            "Generating summaries for {} included papers…",
            included.len().min(20)
        ),
    );

    let mut summaries: Vec<String> = Vec::new();
    for (i, paper) in included.iter().enumerate() {
        send_progress(
            channel,
            tool_call_id,
            &format!("Summarising paper {}/{}…", i + 1, included.len().min(20)),
        );

        if i >= 20 {
            // Fall back to abstract for papers beyond 20
            summaries.push(
                paper
                    .abstract_text
                    .as_deref()
                    .unwrap_or("No abstract available.")
                    .chars()
                    .take(400)
                    .collect(),
            );
            continue;
        }

        let abstract_text = paper
            .abstract_text
            .as_deref()
            .unwrap_or("")
            .chars()
            .take(2000)
            .collect::<String>();

        if abstract_text.is_empty() {
            summaries.push("No abstract available.".into());
            continue;
        }

        let system = "You are a systematic review assistant. Summarise the following paper in 2–3 sentences, focusing on its main findings and relevance. Be concise and factual.";
        let user = format!(
            "Title: {}\n\nAbstract: {}",
            paper.title.replace('"', "'"),
            abstract_text.replace('"', "'")
        );

        let summary = match complete(provider, system, &user).await {
            Ok(s) => s.trim().to_string(),
            Err(_) => abstract_text.chars().take(300).collect(),
        };
        summaries.push(summary);
    }

    // Build PRISMA Mermaid diagram
    let mermaid = build_mermaid(
        total,
        after_det,
        excl_det,
        after_title,
        excl_title,
        after_abstract,
        excl_abstract,
        n_included,
        excl_fulltext,
    );

    // Build included papers table
    let table = build_table(&included);

    // Build per-article section
    let article_sections = included
        .iter()
        .zip(summaries.iter())
        .enumerate()
        .map(|(i, (paper, summary))| {
            let authors: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&paper.authors)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            let doi_link = paper
                .doi
                .as_deref()
                .map(|d| format!("[{d}](https://doi.org/{d})"))
                .unwrap_or_else(|| "—".into());

            format!(
                "### {}. {}\n**Authors:** {}  \n**Year:** {}  \n**DOI:** {}\n\n{}\n",
                i + 1,
                paper.title,
                if authors.is_empty() { "Unknown".into() } else { authors.join(", ") },
                paper.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into()),
                doi_link,
                summary,
            )
        })
        .collect::<Vec<_>>()
        .join("\n---\n\n");

    let research_q = review.research_q.as_deref().unwrap_or("Not specified");
    let now = chrono::Utc::now().format("%Y-%m-%d").to_string();

    let report = format!(
        "# PRISMA Systematic Review Report\n\n\
         **Review:** {name}  \n\
         **Research Question:** {rq}  \n\
         **Generated:** {now}\n\n\
         ---\n\n\
         ## PRISMA Flow Diagram\n\n\
         ```mermaid\n{mermaid}\n```\n\n\
         ## Screening Summary\n\n\
         | Stage | Papers |\n\
         |-------|-------:|\n\
         | Records identified | {total} |\n\
         | Excluded (deterministic) | {excl_det} |\n\
         | Title screened | {after_det} |\n\
         | Excluded at title | {excl_title} |\n\
         | Abstract assessed | {after_title} |\n\
         | Excluded at abstract | {excl_abstract} |\n\
         | Full-text assessed | {after_abstract} |\n\
         | Excluded at full-text | {excl_fulltext} |\n\
         | **Included** | **{n_included}** |\n\n\
         ## Included Studies\n\n\
         {table}\n\n\
         ## Study Summaries\n\n\
         {article_sections}",
        name = review.name,
        rq = research_q,
        now = now,
        mermaid = mermaid,
        total = total,
        excl_det = excl_det,
        after_det = after_det,
        excl_title = excl_title,
        after_title = after_title,
        excl_abstract = excl_abstract,
        after_abstract = after_abstract,
        excl_fulltext = excl_fulltext,
        n_included = n_included,
        table = table,
        article_sections = article_sections,
    );

    let filename = format!("prisma_report_{now}.md", now = now);
    let results_dir = crate::project::results_dir(std::path::Path::new(&review.project_dir));
    std::fs::create_dir_all(&results_dir).ok();
    let file_path = results_dir.join(&filename);
    std::fs::write(&file_path, &report)?;

    let path_str = file_path.to_string_lossy().to_string();

    send_progress(
        channel,
        tool_call_id,
        &format!("Report saved to {path_str}"),
    );

    Ok((report, path_str))
}

#[allow(clippy::too_many_arguments)]
fn build_mermaid(
    total: usize,
    after_det: usize,
    excl_det: usize,
    after_title: usize,
    excl_title: usize,
    after_abstract: usize,
    excl_abstract: usize,
    included: usize,
    excl_fulltext: usize,
) -> String {
    format!(
        r#"flowchart TD
    A["Records identified
(n={total})"] --> B["After deduplication & filters
(n={after_det})"]
    B --> C["Title screened
(n={after_det})"]
    C -- "Excluded n={excl_det}" --> X0["Excluded: det. filter"]
    C --> D["Abstract assessed
(n={after_title})"]
    D -- "Excluded n={excl_title}" --> X1["Excluded: title"]
    D --> E["Full-text assessed
(n={after_abstract})"]
    E -- "Excluded n={excl_abstract}" --> X2["Excluded: abstract"]
    E --> F["Included
(n={included})"]
    F -- "Excluded n={excl_fulltext}" --> X3["Excluded: full-text"]"#,
        total = total,
        after_det = after_det,
        excl_det = excl_det,
        after_title = after_title,
        excl_title = excl_title,
        after_abstract = after_abstract,
        excl_abstract = excl_abstract,
        included = included,
        excl_fulltext = excl_fulltext,
    )
}

fn build_table(papers: &[crate::storage::models::Paper]) -> String {
    if papers.is_empty() {
        return "_No papers included._".into();
    }
    let mut rows = vec!["| # | Title | Authors | Year | DOI |".to_string(),
                        "|---|-------|---------|------|-----|".to_string()];
    for (i, p) in papers.iter().enumerate() {
        let authors: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&p.authors)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .take(3)
            .collect();
        let author_str = if authors.is_empty() {
            "—".into()
        } else if authors.len() < 3 {
            authors.join(", ")
        } else {
            format!("{} et al.", authors[0])
        };
        let doi = p.doi.as_deref().unwrap_or("—");
        let year = p.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into());
        rows.push(format!(
            "| {} | {} | {} | {} | {} |",
            i + 1,
            p.title.replace('|', "\\|"),
            author_str,
            year,
            doi,
        ));
    }
    rows.join("\n")
}
