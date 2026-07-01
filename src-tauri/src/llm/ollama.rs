use futures::StreamExt;
use serde::Deserialize;
use serde_json::json;

use super::{
    byte_stream_to_lines, ChatMessage, ContentPart, Delta, LlmProvider, MessageContent,
    ProviderStream, Role, Tool, ToolCallDelta,
};

pub struct OllamaProvider {
    model: String,
    base_url: String,
    client: reqwest::Client,
}

impl OllamaProvider {
    pub fn new(model: String, base_url: String) -> Self {
        Self {
            model,
            base_url,
            client: reqwest::Client::new(),
        }
    }
}

#[derive(Deserialize)]
struct OllamaChunk {
    message: Option<OllamaMsg>,
    done: bool,
}

#[derive(Deserialize)]
struct OllamaMsg {
    content: Option<String>,
    tool_calls: Option<Vec<OllamaToolCall>>,
}

#[derive(Deserialize)]
struct OllamaToolCall {
    function: OllamaFunction,
}

#[derive(Deserialize)]
struct OllamaFunction {
    name: String,
    arguments: serde_json::Value,
}

/// Flatten ChatMessages into Ollama `/api/chat` message array.
/// Tool results must be separate `role: "tool"` messages (not dropped).
pub(crate) fn to_ollama_messages(messages: Vec<ChatMessage>) -> Vec<serde_json::Value> {
    let mut result = Vec::new();
    for m in messages {
        let role = match m.role {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
        };
        match m.content {
            MessageContent::Text(t) => result.push(json!({"role": role, "content": t})),
            MessageContent::Parts(parts) => {
                let mut tool_calls = Vec::new();
                let mut tool_results = Vec::new();
                let mut texts = Vec::new();

                for part in parts {
                    match part {
                        ContentPart::Text { text } => texts.push(text),
                        ContentPart::ToolUse { id, name, input } => {
                            tool_calls.push(json!({
                                "id": id,
                                "type": "function",
                                "function": {"name": name, "arguments": input}
                            }));
                        }
                        ContentPart::ToolResult { tool_use_id, content } => {
                            tool_results.push(json!({
                                "role": "tool",
                                "content": content,
                                "tool_call_id": tool_use_id,
                            }));
                        }
                    }
                }

                if !tool_calls.is_empty() {
                    let content = if texts.is_empty() {
                        serde_json::Value::Null
                    } else {
                        serde_json::Value::String(texts.join(""))
                    };
                    result.push(json!({
                        "role": role,
                        "content": content,
                        "tool_calls": tool_calls
                    }));
                } else if !texts.is_empty() {
                    result.push(json!({"role": role, "content": texts.join("")}));
                }
                result.extend(tool_results);
            }
        }
    }
    result
}

#[async_trait::async_trait]
impl LlmProvider for OllamaProvider {
    async fn stream_with_tools(
        &self,
        messages: Vec<ChatMessage>,
        tools: Vec<Tool>,
    ) -> anyhow::Result<ProviderStream> {
        let url = format!("{}/api/chat", self.base_url.trim_end_matches('/'));

        let tools_json: Vec<serde_json::Value> = tools
            .into_iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters,
                    }
                })
            })
            .collect();

        let body = json!({
            "model": self.model,
            "messages": to_ollama_messages(messages),
            "tools": tools_json,
            "stream": true,
        });

        let resp = self.client.post(&url).json(&body).send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("Ollama {}: {}", status, text);
        }

        let lines = byte_stream_to_lines(resp.bytes_stream());
        let stream = async_stream::stream! {
            tokio::pin!(lines);
            while let Some(line) = lines.next().await {
                let line = line?;
                let chunk: OllamaChunk = match serde_json::from_str(&line) {
                    Ok(c) => c,
                    Err(e) => {
                        yield Err(anyhow::anyhow!("ollama parse: {e}: {line}"));
                        return;
                    }
                };

                if let Some(msg) = chunk.message {
                    if let Some(content) = msg.content {
                        if !content.is_empty() {
                            yield Ok(Delta::Text(content));
                        }
                    }
                    if let Some(tcs) = msg.tool_calls {
                        for tc in tcs {
                            yield Ok(Delta::ToolCall(ToolCallDelta {
                                id: uuid::Uuid::new_v4().to_string(),
                                name: tc.function.name,
                                arguments: tc.function.arguments.to_string(),
                            }));
                        }
                    }
                }

                if chunk.done {
                    yield Ok(Delta::Done);
                    return;
                }
            }
        };

        Ok(Box::pin(stream))
    }

    fn model_id(&self) -> &str {
        &self.model
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_results_are_not_dropped() {
        let messages = vec![
            ChatMessage {
                role: Role::Assistant,
                content: MessageContent::Parts(vec![
                    ContentPart::ToolUse {
                        id: "tc-1".into(),
                        name: "ask_user".into(),
                        input: json!({"question": "Next?", "choices": ["A", "B"]}),
                    },
                ]),
            },
            ChatMessage {
                role: Role::User,
                content: MessageContent::Parts(vec![ContentPart::ToolResult {
                    tool_use_id: "tc-1".into(),
                    content: "Run a new search".into(),
                }]),
            },
        ];

        let out = to_ollama_messages(messages);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["role"], "assistant");
        assert!(out[0]["tool_calls"].is_array());
        assert_eq!(out[1]["role"], "tool");
        assert_eq!(out[1]["content"], "Run a new search");
        assert_eq!(out[1]["tool_call_id"], "tc-1");
    }
}
