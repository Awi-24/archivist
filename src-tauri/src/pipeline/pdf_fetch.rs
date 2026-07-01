use tauri::ipc::Channel;



use crate::agent::AgentEvent;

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

    let project_dir = std::path::Path::new(&review.project_dir);



    let email = queries::get_setting(&state.db, "user.email")
        .await?
        .unwrap_or_default();

    let scihub_enabled = queries::get_setting(&state.db, crate::sources::scihub::SETTING_ENABLED)
        .await?
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false);
    let scihub_mirrors_raw = queries::get_setting(&state.db, crate::sources::scihub::SETTING_MIRRORS)
        .await?;
    let scihub_mirrors = crate::sources::scihub::parse_mirrors_setting(scihub_mirrors_raw.as_deref());

    let papers = queries::get_papers_by_state(&state.db, review_id, Some("abstract_passed")).await?;

    let total = papers.len();
    let mut fetched = 0usize;
    let mut skipped = 0usize;
    let mut errors = Vec::new();

    for (i, paper) in papers.iter().enumerate() {
        send_progress(
            channel,
            tool_call_id,
            &format!("Fetching PDFs: {}/{total}…", i + 1),
        );

        let candidates = pdf::pdf_candidate_urls(paper.oa_url.as_deref(), paper.doi.as_deref());
        let has_scihub_target = scihub_enabled
            && (paper.doi.as_deref().is_some_and(|d| !d.is_empty())
                || !paper.title.is_empty());
        if candidates.is_empty() && !has_scihub_target {
            skipped += 1;
            continue;
        }

        if queries::has_chunks(&state.db, &paper.id).await? {
            skipped += 1;
            continue;
        }

        let scihub = scihub_enabled.then(|| pdf::ScihubFallback {
            mirrors: &scihub_mirrors,
            search_query: Some(paper.title.as_str()),
        });

        let fetch_result = pdf::fetch_pdf_with_fallbacks(
            &http,
            &candidates,
            paper.doi.as_deref(),
            &email,
            scihub,
        )
        .await;

        let (pdf_bytes, resolved_url) = match fetch_result {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!(
                    "{}: {e}",
                    paper.title.chars().take(40).collect::<String>()
                ));
                skipped += 1;
                continue;
            }
        };



        let disk_path = match pdf::save_to_project_dir(project_dir, &paper.id, &pdf_bytes) {

            Ok(p) => p,

            Err(e) => {

                errors.push(format!(

                    "{}: save failed: {e}",

                    paper.title.chars().take(40).collect::<String>()

                ));

                skipped += 1;

                continue;

            }

        };



        let text = match pdf::extract_text(&pdf_bytes) {

            Ok(t) => t,

            Err(e) => {

                errors.push(format!(

                    "{}: extract failed: {e}",

                    paper.title.chars().take(40).collect::<String>()

                ));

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

            send_progress(
                channel,
                tool_call_id,
                &format!(
                    "Saved PDF: {path_str} via {resolved_url} ({} child chunks, {} parents)",

                    chunk_records.len(),

                    chunk_records

                        .iter()

                        .map(|r| r.parent_idx)

                        .collect::<std::collections::HashSet<_>>()

                        .len()

                ),

            );

            fetched += 1;

        } else {

            skipped += 1;

        }

    }



    send_progress(

        channel,

        tool_call_id,

        &format!("Done: {fetched} fetched, {skipped} skipped"),

    );



    Ok((fetched, skipped, errors))

}


