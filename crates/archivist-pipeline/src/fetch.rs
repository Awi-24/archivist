use archivist_core::{types::Review, ArchivistError, ScreeningState};
use archivist_storage::SqlitePool;
use reqwest::Client;
use serde::Deserialize;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Default, serde::Serialize)]
pub struct FetchReport {
    pub total: usize,
    pub downloaded: usize,
    pub closed_access: usize,
    pub no_doi: usize,
    pub failed: usize,
}

// ── Unpaywall response types ───────────────────────────────────────────────────

#[derive(Deserialize)]
struct UnpaywallResponse {
    is_oa: bool,
    best_oa_location: Option<UnpaywallLocation>,
}

#[derive(Deserialize)]
struct UnpaywallLocation {
    url_for_pdf: Option<String>,
}

// ── Public API ────────────────────────────────────────────────────────────────

/// Downloads Open Access PDFs for all `AbstractInclude` + `AbstractUncertain` records
/// that have a DOI. Updates record state to `FulltextFetched` when download succeeds.
///
/// `email` is forwarded to the Unpaywall polite-pool — it must come from user config,
/// never hardcoded.
pub async fn fetch_pdfs(
    pool: &SqlitePool,
    review: &Review,
    email: &str,
    pdf_dir: &Path,
    on_progress: impl Fn(usize, usize, &str, &str) + Send + Sync,
) -> Result<FetchReport, ArchivistError> {
    tokio::fs::create_dir_all(pdf_dir)
        .await
        .map_err(|e| ArchivistError::Other(format!("create pdf_dir: {}", e)))?;

    let records = archivist_storage::get_records_by_states(
        pool,
        review.id,
        &[
            ScreeningState::AbstractInclude.as_str(),
            ScreeningState::AbstractUncertain.as_str(),
        ],
    )
    .await?;

    let mut report = FetchReport { total: records.len(), ..Default::default() };
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| ArchivistError::Http(e.to_string()))?;

    for (i, record) in records.iter().enumerate() {
        let doi = match &record.doi {
            None => {
                on_progress(i + 1, report.total, &record.title, "no DOI");
                save_acq(pool, record.id, None, None, "no_doi", None).await?;
                report.no_doi += 1;
                continue;
            }
            Some(d) => d.clone(),
        };

        match download_one(&client, pool, record.id, &doi, email, pdf_dir).await {
            Ok(true) => {
                on_progress(i + 1, report.total, &record.title, "downloaded");
                archivist_storage::update_record_state(
                    pool, record.id, ScreeningState::FulltextFetched.as_str(),
                ).await?;
                report.downloaded += 1;
            }
            Ok(false) => {
                on_progress(i + 1, report.total, &record.title, "closed access");
                report.closed_access += 1;
            }
            Err(e) => {
                eprintln!("[fetch] {} — {}", doi, e);
                on_progress(i + 1, report.total, &record.title, "failed");
                save_acq(pool, record.id, Some(&doi), None, "failed", Some(&e.to_string()))
                    .await?;
                report.failed += 1;
            }
        }

        // Polite delay between Unpaywall requests
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    Ok(report)
}

// ── Internal helpers ──────────────────────────────────────────────────────────

/// Returns `Ok(true)` if PDF was downloaded, `Ok(false)` if closed access.
async fn download_one(
    client: &Client,
    pool: &SqlitePool,
    record_id: Uuid,
    doi: &str,
    email: &str,
    pdf_dir: &Path,
) -> Result<bool, ArchivistError> {
    let url = format!("https://api.unpaywall.org/v2/{}?email={}", doi, email);
    let http_resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| ArchivistError::Http(format!("unpaywall: {}", e)))?;

    let status = http_resp.status();
    if !status.is_success() {
        let body = http_resp.text().await.unwrap_or_default();
        return Err(ArchivistError::Http(format!("unpaywall HTTP {}: {}", status, body)));
    }

    let resp: UnpaywallResponse = http_resp
        .json()
        .await
        .map_err(|e| ArchivistError::Http(format!("unpaywall parse: {}", e)))?;

    if !resp.is_oa {
        save_acq(pool, record_id, Some(doi), None, "closed_access", None).await?;
        return Ok(false);
    }

    let pdf_url = resp
        .best_oa_location
        .and_then(|loc| loc.url_for_pdf)
        .ok_or_else(|| ArchivistError::Other("OA article has no direct PDF URL".to_string()))?;

    let bytes = client
        .get(&pdf_url)
        .send()
        .await
        .map_err(|e| ArchivistError::Http(format!("pdf download: {}", e)))?
        .bytes()
        .await
        .map_err(|e| ArchivistError::Http(format!("pdf bytes: {}", e)))?;

    let local_path = pdf_dir.join(format!("{}.pdf", record_id));
    tokio::fs::write(&local_path, &bytes)
        .await
        .map_err(|e| ArchivistError::Other(format!("write pdf: {}", e)))?;

    let path_str = local_path.to_string_lossy().to_string();
    save_acq(pool, record_id, Some(doi), Some(&path_str), "downloaded", None).await?;
    Ok(true)
}

async fn save_acq(
    pool: &SqlitePool,
    record_id: Uuid,
    pdf_url: Option<&str>,
    local_path: Option<&str>,
    status: &str,
    error_msg: Option<&str>,
) -> Result<(), ArchivistError> {
    archivist_storage::save_pdf_acquisition(
        pool,
        Uuid::new_v4(),
        record_id,
        pdf_url,
        local_path,
        status,
        error_msg,
    )
    .await
}
