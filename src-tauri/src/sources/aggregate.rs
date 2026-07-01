use super::{dedupe, PaperRecord, PaperSource};

/// Search multiple sources with multiple query variants until `max_total` unique papers are found.
pub async fn search_until_max(
    sources: &[&dyn PaperSource],
    queries: &[&str],
    max_total: usize,
) -> (Vec<PaperRecord>, Vec<String>) {
    let mut collected: Vec<PaperRecord> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for q in queries {
        if collected.len() >= max_total {
            break;
        }

        for src in sources {
            if collected.len() >= max_total {
                break;
            }
            let need = max_total - collected.len();
            match src.search(q, need).await {
                Ok(records) if !records.is_empty() => {
                    collected.extend(records);
                    collected = dedupe(collected);
                    collected.truncate(max_total);
                }
                Ok(_) => {}
                Err(e) => errors.push(format!("{} [{q}]: {e}", src.name())),
            }
            // Brief pause to reduce API rate-limit errors
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        }
    }

    (collected, errors)
}
