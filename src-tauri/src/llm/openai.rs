use std::collections::HashMap;

use futures::StreamExt;
use serde_json::json;

use super::{
    byte_stream_to_lines, ChatMessage, ContentPart, Delta, LlmProvider, MessageContent,
    ProviderStream, Role, Tool, ToolCallDelta,
};

pub struct OpenAiProvider {
    model: String,
    base_url: String,
    api_key: String,
    client: reqwest::Client,
}

impl OpenAiProvider {
    pub fn new(model: String, base_url: String, api_key: String) -> Self {
        Self { model, base_url, api_key, client: reqwest::Client::new() }
    }
}

fn to_openai_messages(messages: Vec<ChatMessage>) -> Vec<serde_json::Value> {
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
                                "function": {"name": name, "arguments": input.to_string()}
                            }));
                        }
                        ContentPart::ToolResult { tool_use_id, content } => {
                            tool_results.push(json!({
                                "role": "tool",
                                "tool_call_id": tool_use_id,
                                "content": content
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
                    result.push(json!({"role": role, "content": content, "tool_calls": tool_calls}));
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
impl LlmProvider for OpenAiProvider {
    async fn stream_with_tools(
        &self,
        messages: Vec<ChatMessage>,
        tools: Vec<Tool>,
    ) -> anyhow::Result<ProviderStream> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));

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

        let mut body = json!({
            "model": self.model,
            "messages": to_openai_messages(messages),
            "stream": true,
        });
        if !tools_json.is_empty() {
            body["tools"] = json!(tools_json);
        }

        let mut req = self.client.post(&url).json(&body);
        if !self.api_key.is_empty() {
            req = req.bearer_auth(&self.api_key);
        }
        let resp = req.send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("OpenAI {}: {}", status, text);
        }

        let lines = byte_stream_to_lines(resp.bytes_stream());
        let stream = async_stream::stream! {
            tokio::pin!(lines);
            // index -> (id, name, accumulated_arguments)
            let mut pending: HashMap<usize, (String, String, String)> = HashMap::new();

            while let Some(line) = lines.next().await {
                let line = line?;

                let data = if let Some(d) = line.strip_prefix("data: ") { d } else { continue };

                if data.trim() == "[DONE]" {
                    let mut indices: Vec<usize> = pending.keys().copied().collect();
                    indices.sort_unstable();
                    for i in indices {
                        if let Some((id, name, args)) = pending.remove(&i) {
                            yield Ok(Delta::ToolCall(ToolCallDelta { id, name, arguments: args }));
                        }
                    }
                    yield Ok(Delta::Done);
                    return;
                }

                let val: serde_json::Value = match serde_json::from_str(data) {
                    Ok(v) => v,
                    Err(_) => continue,
                };

                let choice = match val["choices"].get(0) {
                    Some(c) => c,
                    None => continue,
                };
                let delta = &choice["delta"];

                if let Some(content) = delta["content"].as_str() {
                    if !content.is_empty() {
                        yield Ok(Delta::Text(content.to_string()));
                    }
                }

                if let Some(tcs) = delta["tool_calls"].as_array() {
                    for tc in tcs {
                        let idx = tc["index"].as_u64().unwrap_or(0) as usize;
                        let entry = pending.entry(idx).or_insert_with(|| (String::new(), String::new(), String::new()));
                        if let Some(id) = tc["id"].as_str() { entry.0 = id.to_string(); }
                        if let Some(name) = tc["function"]["name"].as_str() { entry.1 = name.to_string(); }
                        if let Some(args) = tc["function"]["arguments"].as_str() { entry.2.push_str(args); }
                    }
                }

                if let Some(reason) = choice["finish_reason"].as_str() {
                    if reason == "tool_calls" {
                        let mut indices: Vec<usize> = pending.keys().copied().collect();
                        indices.sort_unstable();
                        for i in indices {
                            if let Some((id, name, args)) = pending.remove(&i) {
                                yield Ok(Delta::ToolCall(ToolCallDelta { id, name, arguments: args }));
                            }
                        }
                    }
                }
            }
        };

        Ok(Box::pin(stream))
    }

    fn model_id(&self) -> &str {
        &self.model
    }
}
