use crate::storage::{queries, DbPool};

/// API keys and polite-pool identity for literature search sources.
#[derive(Debug, Clone, Default)]
pub struct SourceCredentials {
    pub email: String,
    pub openalex_api_key: Option<String>,
    pub semantic_scholar_api_key: Option<String>,
    pub ieee_api_key: Option<String>,
    pub brave_api_key: Option<String>,
    pub serper_key: Option<String>,
    pub tavily_key: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LiteratureApiStatus {
    pub email: bool,
    pub openalex_api_key: bool,
    pub semantic_scholar_api_key: bool,
    pub ieee_api_key: bool,
    pub brave_api_key: bool,
    pub serper_key: bool,
    pub tavily_key: bool,
}

impl SourceCredentials {
    pub async fn load(pool: &DbPool) -> anyhow::Result<Self> {
        Ok(Self {
            email: setting_or_empty(pool, "user.email").await?,
            openalex_api_key: optional_setting(pool, "sources.openalex_api_key", "OPENALEX_API_KEY")
                .await?,
            semantic_scholar_api_key: optional_setting(
                pool,
                "sources.semantic_scholar_api_key",
                "SEMANTIC_SCHOLAR_API_KEY",
            )
            .await?,
            ieee_api_key: optional_setting(pool, "sources.ieee_api_key", "IEEE_API_KEY").await?,
            brave_api_key: optional_setting(pool, "sources.brave_api_key", "BRAVE_API_KEY").await?,
            serper_key: optional_setting(pool, "web.serper_key", "SERPER_API_KEY").await?,
            tavily_key: optional_setting(pool, "web.tavily_key", "TAVILY_API_KEY").await?,
        })
    }

    pub async fn status(pool: &DbPool) -> anyhow::Result<LiteratureApiStatus> {
        let creds = Self::load(pool).await?;
        Ok(LiteratureApiStatus {
            email: !creds.email.is_empty(),
            openalex_api_key: creds.openalex_api_key.is_some(),
            semantic_scholar_api_key: creds.semantic_scholar_api_key.is_some(),
            ieee_api_key: creds.ieee_api_key.is_some(),
            brave_api_key: creds.brave_api_key.is_some(),
            serper_key: creds.serper_key.is_some(),
            tavily_key: creds.tavily_key.is_some(),
        })
    }

    pub async fn save_keys(
        pool: &DbPool,
        openalex: Option<&str>,
        semantic_scholar: Option<&str>,
        ieee: Option<&str>,
        brave: Option<&str>,
        serper: Option<&str>,
        tavily: Option<&str>,
    ) -> anyhow::Result<()> {
        save_if_some(pool, "sources.openalex_api_key", openalex).await?;
        save_if_some(pool, "sources.semantic_scholar_api_key", semantic_scholar).await?;
        save_if_some(pool, "sources.ieee_api_key", ieee).await?;
        save_if_some(pool, "sources.brave_api_key", brave).await?;
        save_if_some(pool, "web.serper_key", serper).await?;
        save_if_some(pool, "web.tavily_key", tavily).await?;
        Ok(())
    }
}

async fn setting_or_empty(pool: &DbPool, key: &str) -> anyhow::Result<String> {
    Ok(queries::get_setting(pool, key)
        .await?
        .unwrap_or_default())
}

async fn optional_setting(
    pool: &DbPool,
    db_key: &str,
    env_key: &str,
) -> anyhow::Result<Option<String>> {
    if let Some(v) = queries::get_setting(pool, db_key).await? {
        if !v.is_empty() {
            return Ok(Some(v));
        }
    }
    Ok(std::env::var(env_key).ok().filter(|s| !s.is_empty()))
}

async fn save_if_some(pool: &DbPool, key: &str, value: Option<&str>) -> anyhow::Result<()> {
    if let Some(v) = value.filter(|s| !s.is_empty()) {
        queries::set_setting(pool, key, v).await?;
    }
    Ok(())
}
