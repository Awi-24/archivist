mod prompt;
mod ui_blocks;

use futures::StreamExt;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::llm::{
    registry::ProviderRegistry, ChatMessage, ContentPart, Delta, MessageContent, Role, Tool,
    ToolCallDelta,
};
use crate::pipeline;
use crate::sources;
use crate::state::AppState;
use crate::storage::{queries, DbPool};

// ── Content blocks (mirrors src/types/messages.ts ContentBlock) ───────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text {
        text: String,
    },
    ToolCall {
        tool_call_id: String,
        tool_name: String,
        input: serde_json::Value,
        status: ToolCallStatus,
        #[serde(skip_serializing_if = "Option::is_none")]
        progress_label: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        summary: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        ui_block: Option<serde_json::Value>,
    },
    MultiChoice {
        prompt_id: String,
        question: String,
        choices: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        selected: Option<String>,
    },
    Checkpoint {
        checkpoint_id: String,
        label: String,
        paper_counts: serde_json::Value,
        created_at: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCallStatus {
    Running,
    Completed,
    Error,
}

// ── Agent events (mirrors src/types/events.ts AgentEvent) ────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    TextDelta {
        delta: String,
    },
    ToolCallStarted {
        tool_call_id: String,
        tool_name: String,
        input: serde_json::Value,
    },
    ToolProgress {
        tool_call_id: String,
        progress_label: String,
    },
    ToolCallCompleted {
        tool_call_id: String,
        summary: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        ui_block: Option<serde_json::Value>,
    },
    AskUser {
        prompt_id: String,
        question: String,
        choices: Vec<String>,
    },
    TurnCompleted {
        turn_id: String,
        blocks: Vec<ContentBlock>,
    },
    Error {
        message: String,
    },
}

// ── Built-in tool definitions ─────────────────────────────────────────────────

pub fn builtin_tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "save_review_plan".into(),
            description: "Save the research question and inclusion/exclusion criteria for this review. Call before screening or search once the protocol is agreed.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "research_question": {"type": "string", "description": "The primary research question (PICO-style when appropriate)"},
                    "inclusion_criteria": {"type": "string", "description": "Inclusion criteria for study selection"},
                    "exclusion_criteria": {"type": "string", "description": "Exclusion criteria (optional)"}
                },
                "required": ["research_question", "inclusion_criteria"]
            }),
        },
        Tool {
            name: "ask_user".into(),
            description: "Ask the user a structured multiple-choice question and wait for their answer. ALWAYS prefer this over open-ended questions in chat text. Provide 2–5 concrete, mutually informative choices (e.g. study designs, next pipeline steps, inclusion options).".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "question": {"type": "string", "description": "The question to pose"},
                    "choices": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Answer options (at least one)"
                    }
                },
                "required": ["question", "choices"]
            }),
        },
        Tool {
            name: "save_checkpoint".into(),
            description: "Save a named checkpoint of the current review state.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "label": {"type": "string", "description": "Short label for this checkpoint"}
                },
                "required": ["label"]
            }),
        },
        Tool {
            name: "get_stats".into(),
            description: "Return paper counts and display an interactive PRISMA screening funnel (Generative UI). Call after search and each screening stage.".into(),
            parameters: serde_json::json!({"type": "object", "properties": {}, "required": []}),
        },
        Tool {
            name: "generate_report".into(),
            description: "Generate a PRISMA markdown report for this review.".into(),
            parameters: serde_json::json!({"type": "object", "properties": {}, "required": []}),
        },
        Tool {
            name: "filter_deterministic".into(),
            description: "Apply rule-based filters (year range, abstract required) to 'identified' papers. Fast, no LLM.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "min_year": {"type": "integer", "description": "Exclude papers published before this year"},
                    "max_year": {"type": "integer", "description": "Exclude papers published after this year"},
                    "require_abstract": {"type": "boolean", "description": "Exclude papers with no abstract (default false)"}
                },
                "required": []
            }),
        },
        Tool {
            name: "screen_titles".into(),
            description: "Batch-screen 'det_passed' paper titles using fast LLM (T2). Moves papers to title_passed or excluded.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "inclusion_criteria": {"type": "string", "description": "Criteria describing which papers should be included"},
                    "batch_size": {"type": "integer", "description": "Papers per LLM batch (default 25)"}
                },
                "required": ["inclusion_criteria"]
            }),
        },
        Tool {
            name: "screen_abstracts".into(),
            description: "Screen 'title_passed' paper abstracts one-by-one using T3 LLM. Moves papers to abstract_passed or excluded.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "inclusion_criteria": {"type": "string", "description": "Criteria describing which papers should be included"}
                },
                "required": ["inclusion_criteria"]
            }),
        },
        Tool {
            name: "search_papers".into(),
            description: "Search academic databases for papers. Stores results and returns count.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query string"},
                    "sources": {
                        "type": "array",
                        "items": {"type": "string", "enum": ["openalex","pubmed","semantic_scholar","crossref","ieee","brave","duckduckgo","scholar_web","web"]},
                        "description": "Databases to search. Defaults to all configured sources."
                    },
                    "max_per_source": {"type": "integer", "description": "Max results per source (default 200, max 2000 with API keys and pagination)"}
                },
                "required": ["query"]
            }),
        },
        Tool {
            name: "fetch_pdfs".into(),
            description: "Download PDFs for 'abstract_passed' papers that have an open-access URL. Extracts text, builds parent/child chunks, and stores embeddings for RAG.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "parent_max_chars": {"type": "integer", "description": "Max chars per parent section (default 2500)"},
                    "child_chunk_size": {"type": "integer", "description": "Child chunk size for embedding search (default 800)"},
                    "child_overlap": {"type": "integer", "description": "Overlap between child chunks (default 150)"}
                },
                "required": []
            }),
        },
        Tool {
            name: "screen_fulltext".into(),
            description: "Full-text screen 'abstract_passed' papers with PDF chunks. Uses multi-query RAG with parent-context expansion.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "inclusion_criteria": {"type": "string", "description": "Criteria describing which papers should be included"},
                    "top_k": {"type": "integer", "description": "Top child chunks before neighbor expansion (default 10)"}
                },
                "required": ["inclusion_criteria"]
            }),
        },
        Tool {
            name: "read_pdf".into(),
            description: "Retrieve the most relevant text chunks from a paper's PDF for a given query. Useful for inspecting specific papers.".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "paper_id": {"type": "string", "description": "The paper's database ID"},
                    "query": {"type": "string", "description": "The query to find relevant chunks for"},
                    "top_k": {"type": "integer", "description": "Top chunks before expansion (default 10)"}
                },
                "required": ["paper_id", "query"]
            }),
        },
    ]
}

// ── Tool execution ────────────────────────────────────────────────────────────

/// Returns (summary_text, optional_ui_block).
async fn execute_tool(
    state: &AppState,
    review_id: &str,
    tool_id: &str,
    tool_name: &str,
    input: &serde_json::Value,
    channel: &Channel<AgentEvent>,
) -> anyhow::Result<(String, Option<serde_json::Value>)> {
    match tool_name {
        "save_review_plan" => {
            let research_question = input["research_question"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string();
            let inclusion = input["inclusion_criteria"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string();
            if research_question.is_empty() || inclusion.is_empty() {
                anyhow::bail!("save_review_plan requires research_question and inclusion_criteria");
            }
            let exclusion = input["exclusion_criteria"]
                .as_str()
                .unwrap_or("")
                .trim();
            let protocol = if exclusion.is_empty() {
                format!("## Inclusion criteria\n{inclusion}")
            } else {
                format!(
                    "## Inclusion criteria\n{inclusion}\n\n## Exclusion criteria\n{exclusion}"
                )
            };
            queries::update_review_fields(
                &state.db,
                review_id,
                Some(&research_question),
                Some(&protocol),
            )
            .await?;
            Ok((
                "Research plan saved (question + protocol/criteria).".into(),
                None,
            ))
        }

        "ask_user" => {
            let question = input["question"].as_str().unwrap_or("").to_string();
            let choices: Vec<String> = input["choices"]
                .as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();

            let prompt_id = uuid::Uuid::new_v4().to_string();
            let (tx, rx) = tokio::sync::oneshot::channel();
            state.ask_user.register(prompt_id.clone(), tx);

            let _ = channel.send(AgentEvent::AskUser {
                prompt_id: prompt_id.clone(),
                question: question.clone(),
                choices: choices.clone(),
            });
            let _ = channel.send(AgentEvent::ToolProgress {
                tool_call_id: tool_id.to_string(),
                progress_label: "Waiting for user response…".into(),
            });

            let answer = tokio::time::timeout(std::time::Duration::from_secs(600), rx)
                .await
                .map_err(|_| anyhow::anyhow!("ask_user timed out after 10 minutes"))?
                .map_err(|_| anyhow::anyhow!("ask_user channel dropped"))?;

            Ok((answer, None))
        }

        "save_checkpoint" => {
            let label = input["label"].as_str().unwrap_or("checkpoint").to_string();
            let papers = queries::get_papers_by_state(&state.db, review_id, None).await?;
            let counts = serde_json::json!({
                "total": papers.len(),
                "pending": papers.iter().filter(|p| p.screening_state == "pending").count(),
                "included": papers.iter().filter(|p| p.screening_state == "included").count(),
                "excluded": papers.iter().filter(|p| p.screening_state == "excluded").count(),
            });
            let cp = queries::insert_checkpoint(
                &state.db,
                review_id,
                None,
                &label,
                &counts.to_string(),
                "{}",
            )
            .await?;
            let ui = serde_json::json!({
                "type": "checkpoint",
                "checkpoint_id": cp.id,
                "label": cp.label,
                "paper_counts": counts,
                "created_at": cp.created_at,
            });
            Ok((format!("Checkpoint '{}' saved.", label), Some(ui)))
        }

        "get_stats" => {
            let papers = queries::get_papers_by_state(&state.db, review_id, None).await?;
            let counts = serde_json::json!({
                "total": papers.len(),
                "identified": papers.iter().filter(|p| p.screening_state == "identified").count(),
                "det_passed": papers.iter().filter(|p| p.screening_state == "det_passed").count(),
                "title_passed": papers.iter().filter(|p| p.screening_state == "title_passed").count(),
                "abstract_passed": papers.iter().filter(|p| p.screening_state == "abstract_passed").count(),
                "included": papers.iter().filter(|p| p.screening_state == "included").count(),
                "excluded": papers.iter().filter(|p| p.screening_state == "excluded").count(),
            });
            let ui = ui_blocks::prisma_funnel_block(&papers);
            Ok((counts.to_string(), Some(ui)))
        }

        "generate_report" => {
            let registry = crate::llm::registry::ProviderRegistry::new(state.db.clone());
            let provider = registry.for_tier("t3").await?;
            let (report_md, file_path) =
                pipeline::report::generate(state, review_id, &*provider, Some(channel), tool_id)
                    .await?;

            let preview: String = report_md.chars().take(400).collect();
            let review = crate::storage::queries::get_review(&state.db, review_id)
                .await?
                .map(|r| r.name)
                .unwrap_or_else(|| review_id.to_string());

            let ui = serde_json::json!({
                "type": "report",
                "path": file_path,
                "title": format!("PRISMA Report: {review}"),
                "preview": preview,
            });
            Ok((format!("Report saved to {file_path}"), Some(ui)))
        }

        "filter_deterministic" => {
            let rules = pipeline::deterministic::Rules {
                min_year: input["min_year"].as_i64(),
                max_year: input["max_year"].as_i64(),
                require_abstract: input["require_abstract"].as_bool().unwrap_or(false),
            };
            let (passed, excluded) =
                pipeline::deterministic::run(state, review_id, &rules, Some(channel), tool_id).await?;
            let papers = queries::get_papers_by_state(&state.db, review_id, None).await?;
            let ui = ui_blocks::prisma_funnel_block(&papers);
            Ok((format!("{passed} passed deterministic filter, {excluded} excluded."), Some(ui)))
        }

        "screen_titles" => {
            let criteria = input["inclusion_criteria"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if criteria.is_empty() {
                anyhow::bail!("screen_titles requires inclusion_criteria");
            }
            let batch = input["batch_size"].as_u64().unwrap_or(25) as usize;
            let registry = crate::llm::registry::ProviderRegistry::new(state.db.clone());
            let provider = registry.for_tier("t2").await?;
            let (passed, excluded) = pipeline::title::run(
                state, review_id, &*provider, &criteria, batch, Some(channel), tool_id,
            )
            .await?;
            let papers = queries::get_papers_by_state(&state.db, review_id, None).await?;
            let ui = ui_blocks::prisma_funnel_block(&papers);
            Ok((format!("{passed} passed title screening, {excluded} excluded."), Some(ui)))
        }

        "screen_abstracts" => {
            let criteria = input["inclusion_criteria"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if criteria.is_empty() {
                anyhow::bail!("screen_abstracts requires inclusion_criteria");
            }
            let registry = crate::llm::registry::ProviderRegistry::new(state.db.clone());
            let provider = registry.for_tier("t3").await?;
            let (passed, excluded) = pipeline::abstract_::run(
                state, review_id, &*provider, &criteria, Some(channel), tool_id,
            )
            .await?;
            let papers = queries::get_papers_by_state(&state.db, review_id, None).await?;
            let ui = ui_blocks::prisma_funnel_block(&papers);
            Ok((format!("{passed} passed abstract screening, {excluded} excluded."), Some(ui)))
        }

        "search_papers" => {
            let query = input["query"].as_str().unwrap_or("").to_string();
            if query.is_empty() {
                anyhow::bail!("search_papers requires a non-empty query");
            }
            let max_per_source =
                input["max_per_source"].as_u64().unwrap_or(200) as usize;
            let max_per_source = max_per_source.min(2000);
            let source_filter: Option<Vec<String>> = input["sources"]
                .as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());

            let creds = sources::credentials::SourceCredentials::load(&state.db).await?;

            let all_sources = sources::build_sources(&creds);

            let active: Vec<Box<dyn sources::PaperSource>> =
                if let Some(filter) = &source_filter {
                    all_sources
                        .into_iter()
                        .filter(|s| filter.contains(&s.name().to_string()))
                        .collect()
                } else {
                    all_sources
                };

            let mut all_records: Vec<sources::PaperRecord> = Vec::new();
            let mut errors: Vec<String> = Vec::new();

            for src in &active {
                let _ = channel.send(AgentEvent::ToolProgress {
                    tool_call_id: tool_id.to_string(),
                    progress_label: format!("Searching {}…", src.name()),
                });
                match src.search(&query, max_per_source).await {
                    Ok(records) => {
                        let _ = channel.send(AgentEvent::ToolProgress {
                            tool_call_id: tool_id.to_string(),
                            progress_label: format!(
                                "{}: {} results",
                                src.name(),
                                records.len()
                            ),
                        });
                        all_records.extend(records);
                    }
                    Err(e) => errors.push(format!("{}: {e}", src.name())),
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }

            let deduped = sources::dedupe(all_records);
            let total = deduped.len();

            let _ = channel.send(AgentEvent::ToolProgress {
                tool_call_id: tool_id.to_string(),
                progress_label: format!("Saving {total} papers to database…"),
            });

            for rec in &deduped {
                let np = rec.to_new_paper(review_id);
                if let Err(e) = queries::upsert_paper(&state.db, &np).await {
                    errors.push(format!("upsert error: {e}"));
                }
            }

            let mut summary = format!("Found and saved {total} unique papers.");
            if !errors.is_empty() {
                summary.push_str(&format!(" Warnings: {}", errors.join("; ")));
            }
            let saved = queries::get_papers_by_state(&state.db, review_id, None).await?;
            let ui = ui_blocks::paper_batch_block(&saved, "Resultados da busca");
            Ok((summary, Some(ui)))
        }

        "fetch_pdfs" => {
            let mut chunking = crate::rag::chunking::ChunkingConfig::default();
            if let Some(v) = input["parent_max_chars"].as_u64() {
                chunking.parent_max_chars = v as usize;
            }
            if let Some(v) = input["child_chunk_size"].as_u64() {
                chunking.child_chunk_size = v as usize;
            }
            if let Some(v) = input["child_overlap"].as_u64() {
                chunking.child_overlap = v as usize;
            }
            let embed_client = crate::rag::embed::EmbedClient::from_db(&state.db).await?;
            let config = pipeline::pdf_fetch::FetchConfig { chunking };
            let (fetched, skipped, errors) = pipeline::pdf_fetch::run(
                state,
                review_id,
                &embed_client,
                &config,
                Some(channel),
                tool_id,
            )
            .await?;

            let mut summary = format!("{fetched} PDFs fetched and embedded, {skipped} skipped.");
            if !errors.is_empty() {
                summary.push_str(&format!(" Errors: {}", errors.join("; ")));
            }
            Ok((summary, None))
        }

        "screen_fulltext" => {
            let criteria = input["inclusion_criteria"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if criteria.is_empty() {
                anyhow::bail!("screen_fulltext requires inclusion_criteria");
            }
            let top_k = input["top_k"].as_u64().unwrap_or(10) as usize;

            let embed_client = crate::rag::embed::EmbedClient::from_db(&state.db).await?;
            let registry = crate::llm::registry::ProviderRegistry::new(state.db.clone());
            let provider = registry.for_tier("t3").await?;

            let retrieval_config = crate::rag::retrieval::RetrievalConfig {
                top_k,
                ..Default::default()
            };

            let (passed, excluded, no_pdf) = pipeline::fulltext::run(
                state,
                review_id,
                &*provider,
                &embed_client,
                &criteria,
                &retrieval_config,
                Some(channel),
                tool_id,
            )
            .await?;

            let papers = queries::get_papers_by_state(&state.db, review_id, None).await?;
            let ui = ui_blocks::prisma_funnel_block(&papers);
            Ok((
                format!(
                    "{passed} papers included, {excluded} excluded, {no_pdf} skipped (no PDF available)."
                ),
                Some(ui),
            ))
        }

        "read_pdf" => {
            let paper_id = input["paper_id"].as_str().unwrap_or("").to_string();
            if paper_id.is_empty() {
                anyhow::bail!("read_pdf requires paper_id");
            }
            let query = input["query"].as_str().unwrap_or("").to_string();
            if query.is_empty() {
                anyhow::bail!("read_pdf requires query");
            }
            let top_k = input["top_k"].as_u64().unwrap_or(10) as usize;

            let embed_client = crate::rag::embed::EmbedClient::from_db(&state.db).await?;

            let retrieval_config = crate::rag::retrieval::RetrievalConfig {
                top_k,
                ..Default::default()
            };
            let context = crate::rag::retrieval::retrieve_context(
                &state.db,
                &paper_id,
                &embed_client,
                &[query],
                &retrieval_config,
            )
            .await?;

            if context.is_empty() {
                return Ok(("No PDF chunks found for this paper. Run fetch_pdfs first.".into(), None));
            }

            Ok((context, None))
        }

        unknown => Ok((format!("Unknown tool: {unknown}"), None)),
    }
}

// ── History helpers ───────────────────────────────────────────────────────────

/// Convert DB message rows → LLM ChatMessages.
/// One DB assistant row may expand into [Assistant, User(tool_results)] pair.
fn db_to_lm_messages(db_msgs: &[crate::storage::models::Message]) -> Vec<ChatMessage> {
    let mut out = Vec::new();
    for m in db_msgs {
        let blocks: Vec<ContentBlock> = match serde_json::from_str(&m.blocks) {
            Ok(b) => b,
            Err(_) => continue,
        };
        match m.role.as_str() {
            "user" => {
                let text: String = blocks
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::Text { text } => Some(text.clone()),
                        ContentBlock::MultiChoice { question, selected, .. } => {
                            let ans = selected.as_deref().unwrap_or("[no answer]");
                            Some(format!("{question}\nAnswer: {ans}"))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                out.push(ChatMessage {
                    role: Role::User,
                    content: MessageContent::Text(text),
                });
            }
            "assistant" => {
                let mut asst_parts: Vec<ContentPart> = Vec::new();
                let mut result_parts: Vec<ContentPart> = Vec::new();
                for b in &blocks {
                    match b {
                        ContentBlock::Text { text } => {
                            asst_parts.push(ContentPart::Text { text: text.clone() });
                        }
                        ContentBlock::ToolCall { tool_call_id, tool_name, input, summary, .. } => {
                            asst_parts.push(ContentPart::ToolUse {
                                id: tool_call_id.clone(),
                                name: tool_name.clone(),
                                input: input.clone(),
                            });
                            result_parts.push(ContentPart::ToolResult {
                                tool_use_id: tool_call_id.clone(),
                                content: summary.as_deref().unwrap_or("").to_string(),
                            });
                        }
                        _ => {}
                    }
                }
                if !asst_parts.is_empty() {
                    out.push(ChatMessage {
                        role: Role::Assistant,
                        content: MessageContent::Parts(asst_parts),
                    });
                }
                if !result_parts.is_empty() {
                    out.push(ChatMessage {
                        role: Role::User,
                        content: MessageContent::Parts(result_parts),
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// Serialize content blocks to JSON string for DB storage.
fn blocks_json(blocks: &[ContentBlock]) -> anyhow::Result<String> {
    Ok(serde_json::to_string(blocks)?)
}

async fn next_turn_index(db: &DbPool, review_id: &str) -> anyhow::Result<i64> {
    let msgs = queries::list_messages(db, review_id).await?;
    Ok(msgs.iter().map(|m| m.turn_index).max().map(|n| n + 1).unwrap_or(0))
}

// ── Main agent entry point ────────────────────────────────────────────────────

pub async fn run_turn(
    state: &AppState,
    review_id: &str,
    user_text: String,
    tier: &str,
    channel: &Channel<AgentEvent>,
) -> anyhow::Result<String> {
    let review = queries::get_review(&state.db, review_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("review not found"))?;

    let papers = queries::get_papers_by_state(&state.db, review_id, None).await?;
    let stats = prompt::ReviewStats {
        total: papers.len(),
        identified: papers.iter().filter(|p| p.screening_state == "identified").count(),
        det_passed: papers.iter().filter(|p| p.screening_state == "det_passed").count(),
        title_passed: papers.iter().filter(|p| p.screening_state == "title_passed").count(),
        abstract_passed: papers.iter().filter(|p| p.screening_state == "abstract_passed").count(),
        included: papers.iter().filter(|p| p.screening_state == "included").count(),
        excluded: papers.iter().filter(|p| p.screening_state == "excluded").count(),
    };
    let api_status = sources::credentials::SourceCredentials::status(&state.db).await?;
    let system_prompt = prompt::build_system_prompt(&review, &api_status, &stats);

    // Load history and build LLM message list
    let history = queries::list_messages(&state.db, review_id).await?;
    let mut lm_messages = db_to_lm_messages(&history);

    lm_messages.insert(
        0,
        ChatMessage {
            role: Role::System,
            content: MessageContent::Text(system_prompt),
        },
    );

    // Append user message
    lm_messages.push(ChatMessage {
        role: Role::User,
        content: MessageContent::Text(user_text.clone()),
    });

    // Save user message to DB
    let user_idx = next_turn_index(&state.db, review_id).await?;
    let user_blocks =
        blocks_json(&[ContentBlock::Text { text: user_text }])?;
    queries::insert_message(&state.db, review_id, "user", user_idx, &user_blocks).await?;

    // Get provider
    let provider = ProviderRegistry::new(state.db.clone()).for_tier(tier).await?;
    let tools = builtin_tools();

    // Agentic loop
    let mut display_blocks: Vec<ContentBlock> = Vec::new();

    loop {
        let mut stream = provider.stream_with_tools(lm_messages.clone(), tools.clone()).await?;

        let mut text_buf = String::new();
        let mut pending_tcs: Vec<ToolCallDelta> = Vec::new();

        while let Some(item) = stream.next().await {
            match item? {
                Delta::Text(t) => {
                    let _ = channel.send(AgentEvent::TextDelta { delta: t.clone() });
                    text_buf.push_str(&t);
                }
                Delta::ToolCall(tc) => {
                    pending_tcs.push(tc);
                }
                Delta::Done => break,
            }
        }

        // Announce tool calls that arrived
        for tc in &pending_tcs {
            let input: serde_json::Value =
                serde_json::from_str(&tc.arguments).unwrap_or_default();
            let _ = channel.send(AgentEvent::ToolCallStarted {
                tool_call_id: tc.id.clone(),
                tool_name: tc.name.clone(),
                input,
            });
        }

        // Build assistant LLM message
        let mut asst_parts: Vec<ContentPart> = Vec::new();
        if !text_buf.is_empty() {
            asst_parts.push(ContentPart::Text { text: text_buf.clone() });
        }
        for tc in &pending_tcs {
            let input: serde_json::Value =
                serde_json::from_str(&tc.arguments).unwrap_or_default();
            asst_parts.push(ContentPart::ToolUse {
                id: tc.id.clone(),
                name: tc.name.clone(),
                input,
            });
        }
        if !asst_parts.is_empty() {
            lm_messages.push(ChatMessage {
                role: Role::Assistant,
                content: MessageContent::Parts(asst_parts),
            });
        }

        // No tool calls → we're done
        if pending_tcs.is_empty() {
            if !text_buf.is_empty() {
                display_blocks.push(ContentBlock::Text { text: text_buf });
            }
            break;
        }

        // Execute tools and collect results
        let mut result_parts: Vec<ContentPart> = Vec::new();
        for tc in &pending_tcs {
            let input: serde_json::Value =
                serde_json::from_str(&tc.arguments).unwrap_or_default();
            let (summary, ui_block) =
                execute_tool(state, review_id, &tc.id, &tc.name, &input, channel)
                    .await
                    .unwrap_or_else(|e| (format!("Error: {e}"), None));

            let _ = channel.send(AgentEvent::ToolCallCompleted {
                tool_call_id: tc.id.clone(),
                summary: summary.clone(),
                ui_block: ui_block.clone(),
            });

            display_blocks.push(ContentBlock::ToolCall {
                tool_call_id: tc.id.clone(),
                tool_name: tc.name.clone(),
                input: input.clone(),
                status: ToolCallStatus::Completed,
                progress_label: None,
                summary: Some(summary.clone()),
                ui_block: ui_block.clone(),
            });

            result_parts.push(ContentPart::ToolResult {
                tool_use_id: tc.id.clone(),
                content: summary,
            });
        }

        // Add initial text (if any) before continuing
        if !text_buf.is_empty() {
            // Already announced via TextDelta; not a separate display block here
            // since tool blocks follow immediately — skip to avoid double rendering
        }

        lm_messages.push(ChatMessage {
            role: Role::User,
            content: MessageContent::Parts(result_parts),
        });
    }

    // Persist assistant message to DB
    let asst_idx = next_turn_index(&state.db, review_id).await?;
    let asst_blocks_json = blocks_json(&display_blocks)?;
    let saved = queries::insert_message(
        &state.db,
        review_id,
        "assistant",
        asst_idx,
        &asst_blocks_json,
    )
    .await?;

    let turn_id = saved.id.clone();

    let _ = channel.send(AgentEvent::TurnCompleted {
        turn_id: turn_id.clone(),
        blocks: display_blocks,
    });

    Ok(turn_id)
}
