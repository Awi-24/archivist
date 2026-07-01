// Headless pipeline runner for integration tests (no Tauri UI).


use crate::llm::registry::ProviderRegistry;

use crate::pipeline::{self, deterministic::Rules, pdf_fetch::FetchConfig};

use crate::rag::embed::EmbedClient;

use crate::sources::{self};

use crate::state::{AppState, AskUserRegistry};

use crate::storage::{init_pool, queries, DbPool};



const DEFAULT_MODEL: &str = "gemma4:31b-cloud";

const DEFAULT_EMBED_MODEL: &str = "text-embedding-nomic-embed-text-v1.5";

const TOOL_ID: &str = "pipeline-test";

pub struct PipelineTestConfig {

    pub model: String,

    pub embed_base_url: String,

    pub embed_model: String,

    pub query: String,

    pub max_papers: usize,

    pub inclusion_criteria: String,

    pub research_question: String,

    pub min_year: Option<i64>,

    pub use_fixtures: bool,

}



impl Default for PipelineTestConfig {

    fn default() -> Self {

        Self {

            model: std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string()),

            embed_base_url: std::env::var("LM_STUDIO_URL")

                .unwrap_or_else(|_| "http://localhost:1234/v1".to_string()),

            embed_model: std::env::var("EMBED_MODEL")

                .unwrap_or_else(|_| DEFAULT_EMBED_MODEL.to_string()),

            query: String::new(),

            max_papers: 10,

            inclusion_criteria: String::new(),

            research_question: String::new(),

            min_year: None,

            use_fixtures: false,

        }

    }

}



pub struct PipelineTestResult {

    pub review_id: String,

    pub report_path: Option<String>,

    pub identified: usize,

    pub det_passed: usize,

    pub title_passed: usize,

    pub abstract_passed: usize,

    pub excluded: usize,

    pub included: usize,

    pub pdfs_fetched: usize,

}



async fn configure_ollama(pool: &DbPool, model: &str) -> anyhow::Result<()> {

    let base = "http://localhost:11434";

    for tier in ["t2", "t3", "t4"] {

        queries::set_setting(pool, &format!("provider.{tier}.name"), "ollama").await?;

        queries::set_setting(pool, &format!("provider.{tier}.model"), model).await?;

        queries::set_setting(pool, &format!("provider.{tier}.base_url"), base).await?;

    }

    Ok(())

}



async fn configure_lmstudio_embed(

    pool: &DbPool,

    base_url: &str,

    model: &str,

) -> anyhow::Result<()> {

    queries::set_setting(pool, "rag.embed_provider", "lmstudio").await?;

    queries::set_setting(pool, "rag.embed_base_url", base_url).await?;

    queries::set_setting(pool, "rag.embed_model", model).await?;

    Ok(())

}



/// Offline fixture papers for CI / dev without live API keys.
fn fixture_papers() -> Vec<sources::PaperRecord> {

    vec![

        sources::PaperRecord {

            source: "fixture".into(),

            source_id: "fix-001".into(),

            title: "A randomized controlled trial of mindfulness-based stress reduction for generalized anxiety disorder in adults".into(),

            authors: vec!["Smith J".into(), "Lee K".into()],

            year: Some(2018),

            abstract_text: Some(

                "This RCT (n=120) compared 8-week MBSR to waitlist control in adults diagnosed with generalized anxiety disorder. MBSR significantly reduced GAD-7 anxiety scores versus control (p<0.01).".into(),

            ),

            doi: Some("10.1000/fix001".into()),

            citations: Some(45),

            oa_url: Some("https://journals.plos.org/plosone/article/file?id=10.1371/journal.pone.0157508&type=printable".into()),

        },

        sources::PaperRecord {

            source: "fixture".into(),

            source_id: "fix-002".into(),

            title: "Brief mindfulness intervention for exam anxiety in university students: a randomized controlled trial".into(),

            authors: vec!["Kim H".into(), "Park S".into()],

            year: Some(2022),

            abstract_text: Some(

                "Randomized controlled trial of 4-week mindfulness training versus active control in 200 university students with exam anxiety. Mindfulness group showed greater anxiety reduction.".into(),

            ),

            doi: Some("10.1000/fix002".into()),

            citations: Some(8),

            oa_url: Some("https://arxiv.org/pdf/1705.01221.pdf".into()),

        },

        sources::PaperRecord {

            source: "fixture".into(),

            source_id: "fix-003".into(),

            title: "Mindfulness meditation and anxiety: a meta-analysis of randomized controlled trials".into(),

            authors: vec!["Chen Y".into()],

            year: Some(2020),

            abstract_text: Some(

                "Systematic review and meta-analysis of 32 RCTs on mindfulness for anxiety. Moderate pooled effect size; not a primary RCT.".into(),

            ),

            doi: Some("10.1000/fix003".into()),

            citations: Some(120),

            oa_url: None,

        },

        sources::PaperRecord {

            source: "fixture".into(),

            source_id: "fix-004".into(),

            title: "Effects of yoga on anxiety: observational cohort study without control group".into(),

            authors: vec!["Patel R".into()],

            year: Some(2019),

            abstract_text: Some(

                "Observational study of 80 yoga practitioners. No randomization or control group.".into(),

            ),

            doi: Some("10.1000/fix004".into()),

            citations: Some(12),

            oa_url: None,

        },

        sources::PaperRecord {

            source: "fixture".into(),

            source_id: "fix-005".into(),

            title: "Randomized trial of mindfulness-based cognitive therapy versus treatment as usual for anxiety disorders".into(),

            authors: vec!["Garcia M".into()],

            year: Some(2021),

            abstract_text: Some(

                "RCT of MBCT versus TAU in 90 adults with anxiety disorders over 12 weeks. MBCT group showed significant improvement on anxiety measures.".into(),

            ),

            doi: Some("10.1000/fix005".into()),

            citations: Some(28),

            oa_url: Some("https://journals.plos.org/plosone/article/file?id=10.1371/journal.pone.0198554&type=printable".into()),

        },

    ]

}



async fn seed_fixture_papers(pool: &DbPool, review_id: &str) -> anyhow::Result<usize> {

    let papers = fixture_papers();

    for rec in &papers {

        queries::upsert_paper(pool, &rec.to_new_paper(review_id)).await?;

    }

    println!("Seeded {} fixture papers (with OA PDF URLs)", papers.len());

    Ok(papers.len())

}



async fn search_papers(
    pool: &DbPool,
    review_id: &str,
    query: &str,
    max: usize,
    use_fixtures: bool,
) -> anyhow::Result<usize> {
    if use_fixtures {
        return seed_fixture_papers(pool, review_id).await;
    }

    let creds = sources::credentials::SourceCredentials::load(pool).await?;

    let built = sources::build_sources(&creds);
    let source_refs: Vec<&dyn sources::PaperSource> = built.iter().map(|s| s.as_ref()).collect();

    println!(
        "Multi-source search ({} sources), target {max} papers, query: {query:?}…",
        source_refs.len()
    );
    let (collected, errors) =
        sources::aggregate::search_until_max(&source_refs, &[query], max).await;

    for e in &errors {
        eprintln!("  search warning: {e}");
    }

    if collected.is_empty() {
        anyhow::bail!("No papers found from configured literature sources");
    }

    for rec in &collected {
        queries::upsert_paper(pool, &rec.to_new_paper(review_id)).await?;
    }
    println!(
        "Saved {} papers total (target {})",
        collected.len(),
        max
    );
    Ok(collected.len())
}



async fn ensure_pdf_candidates(state: &AppState, review_id: &str) -> anyhow::Result<usize> {

    let abs = queries::get_papers_by_state(&state.db, review_id, Some("abstract_passed")).await?;

    if !abs.is_empty() {

        return Ok(abs.len());

    }



    let det = queries::get_papers_by_state(&state.db, review_id, Some("det_passed")).await?;

    let mut promoted = 0usize;

    for paper in det.iter().filter(|p| p.oa_url.as_deref().is_some_and(|u| !u.is_empty())) {

        queries::update_paper_state(&state.db, &paper.id, "abstract_passed", None, None).await?;

        promoted += 1;

        if promoted >= 2 {

            break;

        }

    }

    if promoted > 0 {

        println!("Promoted {promoted} papers to abstract_passed for PDF/RAG test");

    }

    Ok(promoted)

}



fn count_by_state(papers: &[crate::storage::models::Paper], state: &str) -> usize {

    papers.iter().filter(|p| p.screening_state == state).count()

}



pub async fn run_pipeline_test(

    db_path: &std::path::Path,

    project_dir: &std::path::Path,

    config: PipelineTestConfig,

) -> anyhow::Result<PipelineTestResult> {

    std::fs::create_dir_all(project_dir)?;
    crate::project::ensure_scaffold(project_dir)?;

    let pool = init_pool(db_path).await?;

    configure_ollama(&pool, &config.model).await?;

    configure_lmstudio_embed(&pool, &config.embed_base_url, &config.embed_model).await?;



    let registry = ProviderRegistry::new(pool.clone());



    let provider = registry.for_tier("t3").await?;

    println!("Testing Ollama LLM: {} …", config.model);

    let ping = pipeline::complete(&*provider, "Reply with only the word OK.", "Say OK").await?;

    println!("Ollama responded: {}", ping.chars().take(80).collect::<String>());



    let embed_client = EmbedClient::from_db(&pool).await?;

    println!(

        "Testing LM Studio embeddings: {} @ {} …",

        config.embed_model, config.embed_base_url

    );

    let probe = embed_client.embed("pipeline test probe").await?;

    println!("LM Studio embeddings OK (dim={})", probe.len());



    let review = queries::create_review(
        &pool,
        "pipeline-test",
        project_dir.to_str().unwrap_or("."),
        None,
        None,
    )
    .await?;

    let (research_question, inclusion_criteria) = if config.use_fixtures
        && (config.research_question.is_empty() || config.inclusion_criteria.is_empty())
    {
        (
            "What is the effectiveness of mindfulness-based interventions for anxiety?".to_string(),
            "Randomized controlled trials examining mindfulness-based interventions for anxiety in adults".to_string(),
        )
    } else if config.research_question.is_empty() || config.inclusion_criteria.is_empty() {
        anyhow::bail!(
            "Set ARCHIVIST_TEST_RESEARCH_QUESTION and ARCHIVIST_TEST_INCLUSION_CRITERIA for live runs, \
             or ARCHIVIST_TEST_USE_FIXTURES=1 for the offline fixture dataset"
        );
    } else {
        (config.research_question.clone(), config.inclusion_criteria.clone())
    };

    queries::update_review_fields(

        &pool,

        &review.id,

        Some(&research_question),

        None,

    )

    .await?;



    let state = AppState {

        db: pool.clone(),

        ask_user: AskUserRegistry::new(),

    };



    println!("\n── Step 0: Search papers ──");

    if !config.use_fixtures && config.query.is_empty() {
        anyhow::bail!("Set ARCHIVIST_TEST_QUERY for live literature search, or ARCHIVIST_TEST_USE_FIXTURES=1");
    }

    let identified =

        search_papers(&pool, &review.id, &config.query, config.max_papers, config.use_fixtures)

            .await?;

    if identified == 0 {

        anyhow::bail!("No papers found");

    }



    let rules = Rules {

        min_year: config.min_year,

        max_year: None,

        require_abstract: false,

    };

    println!("\n── Step 1: Deterministic filter ──");

    let (det_pass, det_excl) =

        pipeline::deterministic::run(&state, &review.id, &rules, None, TOOL_ID).await?;

    println!("Deterministic: {det_pass} passed, {det_excl} excluded");



    let t2 = registry.for_tier("t2").await?;

    println!("\n── Step 2: Title screening (batch={}) ──", config.max_papers);

    let (title_pass, title_excl) = pipeline::title::run(

        &state,

        &review.id,

        &*t2,

        &inclusion_criteria,

        config.max_papers,

        None,

        TOOL_ID,

    )

    .await?;

    println!("Title: {title_pass} passed, {title_excl} excluded");



    let t3 = registry.for_tier("t3").await?;

    println!("\n── Step 3: Abstract screening ──");

    let (abs_pass, abs_excl) = pipeline::abstract_::run(

        &state,

        &review.id,

        &*t3,

        &inclusion_criteria,

        None,

        TOOL_ID,

    )

    .await?;

    println!("Abstract: {abs_pass} passed, {abs_excl} excluded");



    let pdf_candidates = ensure_pdf_candidates(&state, &review.id).await?;

    if pdf_candidates == 0 {

        eprintln!("Warning: no abstract_passed papers with OA URLs for PDF step");

    }



    println!("\n── Step 4: Fetch PDFs + embed (LM Studio) ──");

    let embed_client = EmbedClient::from_db(&pool).await?;

    let fetch_config = FetchConfig::default();

    let (pdfs_fetched, pdfs_skipped, pdf_errors) = pipeline::pdf_fetch::run(

        &state,

        &review.id,

        &embed_client,

        &fetch_config,

        None,

        TOOL_ID,

    )

    .await?;

    println!("PDFs: {pdfs_fetched} fetched, {pdfs_skipped} skipped");

    if !pdf_errors.is_empty() {

        eprintln!("PDF errors: {}", pdf_errors.join("; "));

    }



    println!("\n── Step 5: Full-text screening (RAG + LLM) ──");
    let retrieval_config = crate::rag::retrieval::RetrievalConfig::default();
    let (ft_pass, ft_excl, ft_no_pdf) = pipeline::fulltext::run(
        &state,
        &review.id,
        &*t3,
        &embed_client,
        &inclusion_criteria,
        &retrieval_config,
        None,
        TOOL_ID,
    )

    .await?;

    println!("Fulltext: {ft_pass} included, {ft_excl} excluded, {ft_no_pdf} no PDF");



    println!("\n── Step 6: Generate PRISMA report ──");

    let (report_md, report_path) =

        pipeline::report::generate(&state, &review.id, &*t3, None, TOOL_ID).await?;

    println!("Report saved: {report_path} ({} chars)", report_md.len());



    let papers = queries::get_papers_by_state(&pool, &review.id, None).await?;



    println!("\n── Final funnel ──");

    for p in &papers {

        let title: String = p.title.chars().take(60).collect();

        println!("  [{:16}] {}", p.screening_state, title);

    }



    let result = PipelineTestResult {

        review_id: review.id,

        report_path: Some(report_path),

        identified: count_by_state(&papers, "identified"),

        det_passed: count_by_state(&papers, "det_passed"),

        title_passed: count_by_state(&papers, "title_passed"),

        abstract_passed: count_by_state(&papers, "abstract_passed"),

        excluded: count_by_state(&papers, "excluded"),

        included: count_by_state(&papers, "included"),

        pdfs_fetched,

    };



    println!("\n══ Pipeline test summary ══");

    println!("  identified:       {}", result.identified);

    println!("  det_passed:       {}", result.det_passed);

    println!("  title_passed:     {}", result.title_passed);

    println!("  abstract_passed:  {}", result.abstract_passed);

    println!("  excluded:         {}", result.excluded);

    println!("  included:         {}", result.included);

    println!("  pdfs_fetched:     {}", result.pdfs_fetched);

    if let Some(ref path) = result.report_path {

        println!("  report:           {path}");

    }



    Ok(result)

}


