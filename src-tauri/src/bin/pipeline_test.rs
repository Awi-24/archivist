use std::path::PathBuf;

use archivist_lib::pipeline_harness::{run_pipeline_test, PipelineTestConfig};

fn env_bool(key: &str) -> Option<bool> {
    std::env::var(key).ok().map(|v| v != "0" && v.to_lowercase() != "false")
}

fn load_config() -> PipelineTestConfig {
    let mut config = PipelineTestConfig::default();

    if let Ok(n) = std::env::var("ARCHIVIST_TEST_MAX_PAPERS") {
        if let Ok(n) = n.parse() {
            config.max_papers = n;
        }
    }
    if let Some(fixtures) = env_bool("ARCHIVIST_TEST_USE_FIXTURES") {
        config.use_fixtures = fixtures;
    }
    if let Ok(y) = std::env::var("ARCHIVIST_TEST_MIN_YEAR") {
        config.min_year = y.parse().ok();
    }
    if config.inclusion_criteria.is_empty() {
        if let Ok(ic) = std::env::var("ARCHIVIST_TEST_INCLUSION_CRITERIA") {
            config.inclusion_criteria = ic;
        }
    }
    if config.research_question.is_empty() {
        if let Ok(rq) = std::env::var("ARCHIVIST_TEST_RESEARCH_QUESTION") {
            config.research_question = rq;
        }
    }
    if config.query.is_empty() {
        if let Ok(q) = std::env::var("ARCHIVIST_TEST_QUERY") {
            config.query = q;
        }
    }

    config
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let test_dir = repo_root.join("teste");
    let db_path = test_dir.join("archivist.db");
    let project_dir = test_dir.join("projeto");

    std::fs::create_dir_all(&test_dir)?;

    let config = load_config();
    println!("Archivist — pipeline E2E completo");
    println!("Diretório: {}", test_dir.display());
    println!("LLM (Ollama): {}", config.model);
    println!("Embeddings (LM Studio): {} @ {}", config.embed_model, config.embed_base_url);
    println!("Query: {}", config.query);
    println!("Pergunta de pesquisa: {}", config.research_question);
    println!("Artigos: {} (fixtures={})\n", config.max_papers, config.use_fixtures);

    let result = run_pipeline_test(&db_path, &project_dir, config).await?;

    if result.pdfs_fetched == 0 {
        anyhow::bail!("PDF step did not fetch any papers — check OA URLs and LM Studio");
    }
    if result.report_path.is_none() {
        anyhow::bail!("Report was not generated");
    }

    println!("\n✓ Pipeline completo OK — artefatos em teste/");
    Ok(())
}
