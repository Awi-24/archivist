use std::time::Duration;

pub const USER_AGENT: &str = "archivist/0.1 (systematic review tool)";

/// GET with exponential backoff on 429/503.
pub async fn get_with_retry(
    client: &reqwest::Client,
    url: &str,
    extra_headers: &[(&str, &str)],
) -> anyhow::Result<reqwest::Response> {
    let mut backoff = Duration::from_secs(2);
    let mut last_err = String::new();

    for attempt in 0..5 {
        let mut req = client.get(url).header("User-Agent", USER_AGENT);
        for (k, v) in extra_headers {
            req = req.header(*k, *v);
        }

        let resp = req.send().await?;
        let status = resp.status();

        if status.is_success() {
            return Ok(resp);
        }

        let body = resp.text().await.unwrap_or_default();
        last_err = format!("HTTP {status}: {}", &body[..body.len().min(300)]);

        if (status.as_u16() == 429 || status.as_u16() == 503) && attempt < 4 {
            tokio::time::sleep(backoff).await;
            backoff *= 2;
            continue;
        }

        anyhow::bail!("{last_err}");
    }

    anyhow::bail!("{last_err}");
}

/// Minimum delay between paginated requests (respect per-source RPS).
pub async fn throttle(min_interval: Duration, last: &mut Option<std::time::Instant>) {
    if let Some(prev) = *last {
        let elapsed = prev.elapsed();
        if elapsed < min_interval {
            tokio::time::sleep(min_interval - elapsed).await;
        }
    }
    *last = Some(std::time::Instant::now());
}
