use futures::StreamExt;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::agent::AgentEvent;
use crate::llm::{ChatMessage, Delta, LlmProvider, MessageContent, Role};
use crate::storage::{queries, DbPool};

pub fn send_progress(
    channel: Option<&Channel<AgentEvent>>,
    tool_call_id: &str,
    progress_label: &str,
) {
    let event = AgentEvent::ToolProgress {
        tool_call_id: tool_call_id.to_string(),
        progress_label: progress_label.to_string(),
    };
    match channel {
        Some(ch) => {
            let _ = ch.send(event);
        }
        None => eprintln!("[{tool_call_id}] {progress_label}"),
    }
}

pub mod abstract_;
pub mod deterministic;
pub mod fulltext;
pub mod log;
pub mod pdf_fetch;
pub mod report;
pub mod title;

// ── Shared screening decision ─────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenDecision {
    pub paper_id: String,
    pub decision: Decision,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Include,
    Exclude,
}

impl Decision {
    pub fn from_str(s: &str) -> Self {
        if s.to_lowercase().contains("include") {
            Decision::Include
        } else {
            Decision::Exclude
        }
    }
}

// ── Shared LLM completion (non-streaming, no tools) ──────────────────────────

pub async fn complete(
    provider: &dyn LlmProvider,
    system: &str,
    user: &str,
) -> anyhow::Result<String> {
    let messages = vec![
        ChatMessage { role: Role::System, content: MessageContent::Text(system.to_string()) },
        ChatMessage { role: Role::User, content: MessageContent::Text(user.to_string()) },
    ];
    let mut stream = provider.stream_with_tools(messages, vec![]).await?;
    let mut text = String::new();
    while let Some(item) = stream.next().await {
        match item? {
            Delta::Text(t) => text.push_str(&t),
            Delta::Done => break,
            _ => {}
        }
    }
    Ok(text)
}

/// Extract JSON from LLM output that may include markdown fences.
pub fn extract_json(text: &str) -> &str {
    let s = text.trim();
    if let Some(pos) = s.find("```") {
        let inner = s[pos + 3..].trim_start_matches("json").trim_start_matches('\n');
        if let Some(end) = inner.rfind("```") {
            return inner[..end].trim();
        }
    }
    // Fall back to first JSON structure
    if let Some(pos) = s.find('[').or_else(|| s.find('{')) {
        return &s[pos..];
    }
    s
}

// ── Auto-checkpoint ───────────────────────────────────────────────────────────

pub async fn auto_checkpoint(
    db: &DbPool,
    review_id: &str,
    label: &str,
    channel: Option<&Channel<AgentEvent>>,
    tool_call_id: &str,
) -> anyhow::Result<()> {
    let papers = queries::get_papers_by_state(db, review_id, None).await?;

    let counts = |state: &str| papers.iter().filter(|p| p.screening_state == state).count();
    let paper_counts = serde_json::json!({
        "identified": counts("identified"),
        "det_passed": counts("det_passed"),
        "title_passed": counts("title_passed"),
        "abstract_passed": counts("abstract_passed"),
        "included": counts("included"),
        "excluded": counts("excluded"),
    });

    let cp = queries::insert_checkpoint(
        db,
        review_id,
        None,
        label,
        &paper_counts.to_string(),
        "{}",
    )
    .await?;

    send_progress(
        channel,
        tool_call_id,
        &format!("Checkpoint '{}' saved (id: {})", label, cp.id),
    );

    Ok(())
}
