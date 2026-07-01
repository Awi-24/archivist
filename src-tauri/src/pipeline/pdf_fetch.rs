use std::path::Path;

use tauri::ipc::Channel;

use crate::agent::AgentEvent;
use crate::pipeline::log::PipelineLogger;
use crate::rag::{chunking::ChunkingConfig, embed::EmbedClient, pdf};
use crate::state::AppState;
use crate::storage::queries;

use super::send_progress;

#[derive(Default)]
pub struct FetchConfig {
    pub chunking: ChunkingConfig,
}

pub async fn run(
    state: &AppState,
    review_id: &str,
    embed_client: &EmbedClient,
    config: &FetchConfig,
    channel: Option<&Channel<AgentEvent>>,
    tool_call_id: &str,
) -> anyhow::Result<(usize, usize, Vec<String>)> {
    let http = reqwest::Client::new();
    let review = queries::get_review(&state.db, review_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("review not found"))?;
    let project_dir = Path::new(&review.project_dir);

    let logger = PipelineLogger::open(project_dir, review_id, "fetch_pdfs")?;

    let email = queries::get_setting(&state.db, "user.email")
        .await?
        .unwrap_or_default();

    let papers = queries::get_papers_by_state(&state.db, review_id, Some("abstract_passed")).await?;
    let total = papers.len();
    let mut fetched = 0usize;
    let mut skipped = 0usize;
    let mut errors = Vec::new();
    let mut manual_needed: Vec<String> = Vec::new();

    logger.info(
        channel,
        &format!("fetch_pdfs started for {total} abstract_passed papers"),
        None,
    );

    for (i, paper) in papers.iter().enumerate() {
        send_progress(
            channel,
            tool_call_id,
            &format!("Fetching PDFs: {}/{total}…", i + 1),
        );

        let candidates = pdf::pdf_candidate_urls(paper.oa_url.as_deref(), paper.doi.as_deref());
        if candidates.is_empty() {
            skipped += 1;
            let hints = pdf::manual_download_hints(paper.doi.as_deref(), paper.oa_url.as_deref());
            let msg = format!("no official PDF URL in metadata — manual download: {hints}");
            manual_needed.push(format!("{}: {hints}", paper.title.chars().take(50).collect::<String>()));
            logger.paper_result(channel, &paper.id, "skipped", &msg);
            continue;
        }

        if queries::has_chunks(&state.db, &paper.id).await? {
            skipped += 1;
            logger.paper_result(channel, &paper.id, "skipped", "already chunked");
            continue;
        }

        let fetch_result = pdf::fetch_pdf_with_fallbacks(
            &http,
            &candidates,
            paper.doi.as_deref(),
            &email,
        )
        .await;

        let (pdf_bytes, resolved_url) = match fetch_result {
            Ok(r) => r,
            Err(e) => {
                let hints = pdf::manual_download_hints(paper.doi.as_deref(), paper.oa_url.as_deref());
                let err_str = format!("{e:#} — manual download: {hints}");
                manual_needed.push(format!(
                    "{}: {hints}",
                    paper.title.chars().take(50).collect::<String>()
                ));
                errors.push(format!(
                    "{}: {err_str}",
                    paper.title.chars().take(40).collect::<String>()
                ));
                logger.paper_result(channel, &paper.id, "failed", &err_str);
                skipped += 1;
                continue;
            }
        };

        let disk_path = match pdf::save_to_project_dir(project_dir, &paper.id, &pdf_bytes) {
            Ok(p) => p,
            Err(e) => {
                let msg = format!("save failed: {e}");
                errors.push(format!(
                    "{}: {msg}",
                    paper.title.chars().take(40).collect::<String>()
                ));
                logger.paper_result(channel, &paper.id, "failed", &msg);
                skipped += 1;
                continue;
            }
        };

        let text = match pdf::extract_text(&pdf_bytes) {
            Ok(t) => t,
            Err(e) => {
                let msg = format!("extract failed: {e}");
                errors.push(format!(
                    "{}: {msg}",
                    paper.title.chars().take(40).collect::<String>()
                ));
                logger.paper_result(channel, &paper.id, "failed", &msg);
                skipped += 1;
                continue;
            }
        };

        let chunk_records = crate::rag::chunking::build_chunks(&text, &config.chunking);
        let mut chunk_errors = false;
        for record in &chunk_records {
            let emb = match embed_client.embed(&record.child_text).await {
                Ok(e) => e,
                Err(e) => {
                    errors.push(format!("embed error: {e}"));
                    chunk_errors = true;
                    break;
                }
            };
            let emb_bytes = crate::rag::embed::encode(&emb);
            queries::insert_pdf_chunk(
                &state.db,
                &paper.id,
                record.chunk_idx,
                &record.child_text,
                record.parent_idx,
                &record.parent_text,
                Some(&emb_bytes),
            )
            .await?;
        }

        if !chunk_errors {
            let path_str = disk_path.to_string_lossy().to_string();
            queries::update_paper_pdf_path(&state.db, &paper.id, &path_str).await?;
            logger.paper_result(
                channel,
                &paper.id,
                "fetched",
                &format!("{path_str} via {resolved_url}"),
            );
            send_progress(
                channel,
                tool_call_id,
                &format!(
                    "Saved PDF: {path_str} via {resolved_url} ({} child chunks)",
                    chunk_records.len()
                ),
            );
            fetched += 1;
        } else {
            skipped += 1;
        }
    }

    if !manual_needed.is_empty() {
        errors.push(format!(
            "{} paper(s) need manual PDF download (official sources only): {}",
            manual_needed.len(),
            manual_needed.join(" | ")
        ));
    }

    let summary = format!("{fetched} fetched, {skipped} skipped");
    logger.completed(channel, &summary);
    send_progress(channel, tool_call_id, &format!("Done: {summary}"));

    Ok((fetched, skipped, errors))
}
