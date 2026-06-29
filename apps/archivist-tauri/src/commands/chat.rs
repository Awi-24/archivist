use archivist_core::traits::{ChatMessage, ChatRequest, LlmProvider, Role};
use archivist_llm::{OllamaProvider, OpenAiCompatProvider};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

#[derive(Deserialize)]
pub struct ChatMessagePayload {
    pub role: String,
    pub content: String,
}

#[tauri::command]
pub async fn chat_completion(
    state: State<'_, AppState>,
    review_id: String,
    messages: Vec<ChatMessagePayload>,
    system_context: Option<String>,
) -> Result<String, String> {
    let s = state.get_settings();

    let system = if let Some(ctx) = system_context {
        ctx
    } else if let Ok(pool) = state.get_pool() {
        if let Ok(uid) = Uuid::parse_str(&review_id) {
            if let Ok(Some(review)) = archivist_storage::get_review(&pool, uid).await {
                format!(
                    "You are a research assistant helping with a systematic review.\n\
                     Research question: {}\n\
                     Inclusion criteria: {}\n\
                     Exclusion criteria: {}\n\
                     Assist the researcher with their queries about search strategy, \
                     PRISMA methodology, and screening decisions.",
                    review.research_question,
                    review.inclusion_criteria.join("; "),
                    review.exclusion_criteria.join("; ")
                )
            } else {
                default_system()
            }
        } else {
            default_system()
        }
    } else {
        default_system()
    };

    let chat_messages: Vec<ChatMessage> = messages
        .into_iter()
        .map(|m| ChatMessage {
            role: if m.role == "assistant" { Role::Assistant } else { Role::User },
            content: m.content,
        })
        .collect();

    let req = ChatRequest { system, messages: chat_messages, max_tokens: 1024 };

    let provider: Box<dyn LlmProvider> = match s.t2_provider.as_str() {
        "openai" => Box::new(OpenAiCompatProvider::new_plain(&s.t2_url, "", &s.t2_model)),
        _ => Box::new(OllamaProvider::new(&s.t2_url, &s.t2_model)),
    };

    let resp = provider.complete(req).await.map_err(|e| e.to_string())?;
    Ok(resp.content)
}

fn default_system() -> String {
    "You are a helpful research assistant for systematic literature reviews. \
     Help the user with search strategies, PRISMA methodology, and screening decisions."
        .to_string()
}
