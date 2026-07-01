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
        Self { model, base_url, client: reqwest::Client::new() }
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

fn to_ollama_messages(messages: Vec<ChatMessage>) -> Vec<serde_json::Value> {
    messages
        .into_iter()
        .map(|m| {
            let role = match m.role {
                Role::System => "system",
                Role::User => "user",
                Role::Assistant => "assistant",
                Role::Tool => "tool",
            };
            match m.content {
                MessageContent::Text(t) => json!({"role": role, "content": t}),
                MessageContent::Parts(parts) => {
                    let content: String = parts
                        .iter()
                        .filter_map(|p| {
                            if let ContentPart::Text { text } = p {
                                Some(text.as_str())
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("");
                    let tool_calls: Vec<serde_json::Value> = parts
                        .iter()
                        .filter_map(|p| {
                            if let ContentPart::ToolUse { name, input, .. } = p {
                                Some(json!({"function": {"name": name, "arguments": input}}))
                            } else {
                                None
                            }
                        })
                        .collect();
                    if tool_calls.is_empty() {
                        json!({"role": role, "content": content})
                    } else {
                        json!({"role": role, "content": content, "tool_calls": tool_calls})
                    }
                }
            }
        })
        .collect()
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
