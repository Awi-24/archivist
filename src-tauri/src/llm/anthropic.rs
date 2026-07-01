use std::collections::HashMap;

use futures::StreamExt;
use serde_json::json;

use super::{
    byte_stream_to_lines, ChatMessage, ContentPart, Delta, LlmProvider, MessageContent,
    ProviderStream, Role, Tool, ToolCallDelta,
};

pub struct AnthropicProvider {
    model: String,
    api_key: String,
    client: reqwest::Client,
}

impl AnthropicProvider {
    pub fn new(model: String, api_key: String) -> Self {
        Self { model, api_key, client: reqwest::Client::new() }
    }
}

fn to_anthropic_messages(messages: Vec<ChatMessage>) -> (Option<String>, Vec<serde_json::Value>) {
    let mut system = None;
    let mut result = Vec::new();

    for m in messages {
        match m.role {
            Role::System => {
                if let MessageContent::Text(t) = m.content {
                    system = Some(t);
                }
            }
            role => {
                let role_str = match role {
                    Role::User | Role::Tool => "user",
                    Role::Assistant => "assistant",
                    Role::System => unreachable!(),
                };
                let content = match m.content {
                    MessageContent::Text(t) => json!([{"type": "text", "text": t}]),
                    MessageContent::Parts(parts) => {
                        let blocks: Vec<serde_json::Value> = parts
                            .into_iter()
                            .map(|p| match p {
                                ContentPart::Text { text } => json!({"type": "text", "text": text}),
                                ContentPart::ToolUse { id, name, input } => {
                                    json!({"type": "tool_use", "id": id, "name": name, "input": input})
                                }
                                ContentPart::ToolResult { tool_use_id, content } => {
                                    json!({"type": "tool_result", "tool_use_id": tool_use_id, "content": content})
                                }
                            })
                            .collect();
                        json!(blocks)
                    }
                };
                result.push(json!({"role": role_str, "content": content}));
            }
        }
    }
    (system, result)
}

#[async_trait::async_trait]
impl LlmProvider for AnthropicProvider {
    async fn stream_with_tools(
        &self,
        messages: Vec<ChatMessage>,
        tools: Vec<Tool>,
    ) -> anyhow::Result<ProviderStream> {
        let (system, anthropic_messages) = to_anthropic_messages(messages);

        let tools_json: Vec<serde_json::Value> = tools
            .into_iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "description": t.description,
                    "input_schema": t.parameters,
                })
            })
            .collect();

        let mut body = json!({
            "model": self.model,
            "max_tokens": 4096,
            "messages": anthropic_messages,
            "stream": true,
        });
        if let Some(sys) = system {
            body["system"] = json!(sys);
        }
        if !tools_json.is_empty() {
            body["tools"] = json!(tools_json);
        }

        let resp = self
            .client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("Anthropic {}: {}", status, text);
        }

        let lines = byte_stream_to_lines(resp.bytes_stream());
        let stream = async_stream::stream! {
            tokio::pin!(lines);
            // index -> (id, name, accumulated_input_json)
            let mut tool_blocks: HashMap<usize, (String, String, String)> = HashMap::new();
            let mut current_event = String::new();

            while let Some(line) = lines.next().await {
                let line = line?;

                if let Some(event) = line.strip_prefix("event: ") {
                    current_event = event.to_string();
                    continue;
                }

                let data = if let Some(d) = line.strip_prefix("data: ") { d } else { continue };
                let val: serde_json::Value = match serde_json::from_str(data) {
                    Ok(v) => v,
                    Err(_) => continue,
                };

                match current_event.as_str() {
                    "content_block_start" => {
                        let idx = val["index"].as_u64().unwrap_or(0) as usize;
                        let block = &val["content_block"];
                        if block["type"].as_str() == Some("tool_use") {
                            let id = block["id"].as_str().unwrap_or("").to_string();
                            let name = block["name"].as_str().unwrap_or("").to_string();
                            tool_blocks.insert(idx, (id, name, String::new()));
                        }
                    }
                    "content_block_delta" => {
                        let idx = val["index"].as_u64().unwrap_or(0) as usize;
                        let delta = &val["delta"];
                        match delta["type"].as_str() {
                            Some("text_delta") => {
                                if let Some(text) = delta["text"].as_str() {
                                    if !text.is_empty() {
                                        yield Ok(Delta::Text(text.to_string()));
                                    }
                                }
                            }
                            Some("input_json_delta") => {
                                if let Some(partial) = delta["partial_json"].as_str() {
                                    if let Some(entry) = tool_blocks.get_mut(&idx) {
                                        entry.2.push_str(partial);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    "content_block_stop" => {
                        let idx = val["index"].as_u64().unwrap_or(0) as usize;
                        if let Some((id, name, args)) = tool_blocks.remove(&idx) {
                            yield Ok(Delta::ToolCall(ToolCallDelta { id, name, arguments: args }));
                        }
                    }
                    "message_stop" => {
                        yield Ok(Delta::Done);
                        return;
                    }
                    _ => {}
                }
            }
        };

        Ok(Box::pin(stream))
    }

    fn model_id(&self) -> &str {
        &self.model
    }
}
