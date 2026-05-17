use std::collections::HashMap;

use async_stream::try_stream;
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::Client;
use serde_json::json;
use tracing::debug;

use crate::error::{ProviderError, ProviderResult};
use crate::provider::Provider;
use crate::sse::{data_payload_from_sse_event, events_from_byte_stream};
use crate::types::{
    ChatRequest, ChatResponse, Choice, FunctionStreamPart, Message, MessageRole, StreamChunk,
    StreamChoice, StreamDelta, ToolCall, ToolCallStreamPart, ToolDefinition,
};

pub struct AnthropicProvider {
    client: Client,
    api_key: String,
    default_model: String,
}

impl AnthropicProvider {
    pub fn new(api_key: impl Into<String>, default_model: impl Into<String>) -> Self {
        Self {
            client: Client::new(),
            api_key: api_key.into(),
            default_model: default_model.into(),
        }
    }
}

fn build_anthropic_messages(messages: &[Message]) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < messages.len() {
        let m = &messages[i];
        match m.role {
            MessageRole::System => {
                i += 1;
            }
            MessageRole::User => {
                out.push(json!({
                    "role": "user",
                    "content": m.content,
                }));
                i += 1;
            }
            MessageRole::Assistant => {
                if let Some(ref tcalls) = m.tool_calls {
                    let mut blocks = Vec::new();
                    if !m.content.is_empty() {
                        blocks.push(json!({"type": "text", "text": m.content}));
                    }
                    for t in tcalls {
                        let input: serde_json::Value =
                            serde_json::from_str(&t.arguments).unwrap_or(json!({}));
                        blocks.push(json!({
                            "type": "tool_use",
                            "id": t.id,
                            "name": t.name,
                            "input": input,
                        }));
                    }
                    out.push(json!({ "role": "assistant", "content": blocks }));
                    i += 1;
                    let mut results = Vec::new();
                    while i < messages.len() && messages[i].role == MessageRole::Tool {
                        let tid = messages[i]
                            .tool_call_id
                            .clone()
                            .unwrap_or_default();
                        results.push(json!({
                            "type": "tool_result",
                            "tool_use_id": tid,
                            "content": messages[i].content,
                        }));
                        i += 1;
                    }
                    if !results.is_empty() {
                        out.push(json!({ "role": "user", "content": results }));
                    }
                } else {
                    out.push(json!({
                        "role": "assistant",
                        "content": m.content,
                    }));
                    i += 1;
                }
            }
            MessageRole::Tool => {
                let tid = m.tool_call_id.clone().unwrap_or_default();
                out.push(json!({
                    "role": "user",
                    "content": [{
                        "type": "tool_result",
                        "tool_use_id": tid,
                        "content": m.content,
                    }],
                }));
                i += 1;
            }
        }
    }
    out
}

fn anthropic_tools_array(tools: &[ToolDefinition]) -> Vec<serde_json::Value> {
    tools
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "input_schema": t.parameters,
            })
        })
        .collect()
}

fn parse_anthropic_non_stream(resp_json: &serde_json::Value, fallback_model: &str) -> ChatResponse {
    let id = resp_json
        .get("id")
        .and_then(|id| id.as_str())
        .unwrap_or("")
        .to_string();
    let model = resp_json
        .get("model")
        .and_then(|m| m.as_str())
        .unwrap_or(fallback_model)
        .to_string();

    let mut text = String::new();
    let mut tool_calls: Vec<ToolCall> = Vec::new();
    if let Some(arr) = resp_json.get("content").and_then(|c| c.as_array()) {
        for block in arr {
            let typ = block.get("type").and_then(|t| t.as_str()).unwrap_or("");
            if typ == "text" {
                if let Some(t) = block.get("text").and_then(|x| x.as_str()) {
                    text.push_str(t);
                }
            } else if typ == "tool_use" {
                let id = block
                    .get("id")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let name = block
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let input = block.get("input").cloned().unwrap_or(json!({}));
                let arguments = serde_json::to_string(&input).unwrap_or_else(|_| "{}".to_string());
                tool_calls.push(ToolCall {
                    id,
                    name,
                    arguments,
                });
            }
        }
    }

    let usage = resp_json.get("usage").map(|u| crate::types::UsageInfo {
        prompt_tokens: u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        completion_tokens: u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        total_tokens: u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32
            + u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
    });

    let finish_reason = resp_json
        .get("stop_reason")
        .and_then(|s| s.as_str())
        .map(String::from);

    ChatResponse {
        id,
        model,
        choices: vec![Choice {
            index: 0,
            message: Message {
                role: MessageRole::Assistant,
                content: text,
                tool_calls: if tool_calls.is_empty() {
                    None
                } else {
                    Some(tool_calls)
                },
                tool_call_id: None,
            },
            finish_reason,
        }],
        usage,
    }
}

#[async_trait::async_trait]
impl Provider for AnthropicProvider {
    fn name(&self) -> &str {
        "anthropic"
    }

    fn default_model(&self) -> &str {
        &self.default_model
    }

    async fn chat(&self, request: ChatRequest) -> ProviderResult<ChatResponse> {
        let url = "https://api.anthropic.com/v1/messages";
        let model = request.model.clone();

        let system_message = request
            .messages
            .iter()
            .find(|m| m.role == MessageRole::System)
            .map(|m| m.content.clone());

        let messages = build_anthropic_messages(&request.messages);

        let mut body = serde_json::Map::new();
        body.insert("model".to_string(), serde_json::Value::String(model.clone()));
        body.insert(
            "messages".to_string(),
            serde_json::Value::Array(messages),
        );

        if let Some(system) = system_message {
            body.insert("system".to_string(), serde_json::Value::String(system));
        }

        if let Some(temp) = request.temperature {
            body.insert(
                "temperature".to_string(),
                serde_json::Value::Number(
                    serde_json::Number::from_f64(temp)
                        .unwrap_or_else(|| serde_json::Number::from_f64(1.0).unwrap()),
                ),
            );
        }

        if let Some(max) = request.max_tokens {
            body.insert(
                "max_tokens".to_string(),
                serde_json::Value::Number(serde_json::Number::from(max)),
            );
        } else {
            body.insert(
                "max_tokens".to_string(),
                serde_json::Value::Number(serde_json::Number::from(4096)),
            );
        }

        if let Some(ref tools) = request.tools {
            if !tools.is_empty() {
                body.insert(
                    "tools".to_string(),
                    serde_json::Value::Array(anthropic_tools_array(tools)),
                );
            }
        }

        let resp = self
            .client
            .post(url)
            .json(&body)
            .header("anthropic-version", "2023-06-01")
            .header("x-api-key", &self.api_key)
            .header("content-type", "application/json")
            .send()
            .await?;

        let status = resp.status().as_u16();

        if !resp.status().is_success() {
            let error_body = resp.text().await.unwrap_or_default();
            return Err(match status {
                401 => ProviderError::InvalidApiKey,
                404 => ProviderError::ModelNotFound(model),
                429 => ProviderError::RateLimit(None),
                _ => ProviderError::ApiError {
                    status,
                    message: error_body,
                },
            });
        }

        let resp_json: serde_json::Value = resp.json().await?;
        Ok(parse_anthropic_non_stream(&resp_json, &self.default_model))
    }

    async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> ProviderResult<BoxStream<'static, ProviderResult<StreamChunk>>> {
        let url = "https://api.anthropic.com/v1/messages";
        let model = request.model.clone();

        let system_message = request
            .messages
            .iter()
            .find(|m| m.role == MessageRole::System)
            .map(|m| m.content.clone());

        let messages = build_anthropic_messages(&request.messages);

        let mut body = serde_json::Map::new();
        body.insert("model".to_string(), serde_json::Value::String(model));
        body.insert(
            "messages".to_string(),
            serde_json::Value::Array(messages),
        );
        body.insert("stream".to_string(), serde_json::Value::Bool(true));

        if let Some(system) = system_message {
            body.insert("system".to_string(), serde_json::Value::String(system));
        }

        if let Some(max) = request.max_tokens {
            body.insert(
                "max_tokens".to_string(),
                serde_json::Value::Number(serde_json::Number::from(max)),
            );
        } else {
            body.insert(
                "max_tokens".to_string(),
                serde_json::Value::Number(serde_json::Number::from(4096)),
            );
        }

        if let Some(ref tools) = request.tools {
            if !tools.is_empty() {
                body.insert(
                    "tools".to_string(),
                    serde_json::Value::Array(anthropic_tools_array(tools)),
                );
            }
        }

        let resp = self
            .client
            .post(url)
            .json(&body)
            .header("anthropic-version", "2023-06-01")
            .header("x-api-key", &self.api_key)
            .header("content-type", "application/json")
            .send()
            .await?;

        let status = resp.status().as_u16();

        if !resp.status().is_success() {
            let error_body = resp.text().await.unwrap_or_default();
            return Err(match status {
                401 => ProviderError::InvalidApiKey,
                404 => ProviderError::ModelNotFound(self.default_model.clone()),
                429 => ProviderError::RateLimit(None),
                _ => ProviderError::ApiError {
                    status,
                    message: error_body,
                },
            });
        }

        let default_model = self.default_model.clone();
        let byte_stream = resp.bytes_stream();
        let sse = events_from_byte_stream(byte_stream);

        let stream = try_stream! {
            #[derive(Debug)]
            struct ToolAcc {
                id: String,
                name: String,
                args: String,
            }
            let mut tools_in_progress: HashMap<u32, ToolAcc> = HashMap::new();

            futures::pin_mut!(sse);
            while let Some(ev) = sse.next().await {
                let raw = ev.map_err(|e| ProviderError::StreamError(e))?;
                let payload = match data_payload_from_sse_event(&raw) {
                    Some(p) => p,
                    None => continue,
                };
                if payload.trim() == "[DONE]" {
                    break;
                }
                let event_data: serde_json::Value = serde_json::from_str(payload.trim())
                    .map_err(|e| ProviderError::StreamError(format!("Failed to parse SSE: {}", e)))?;

                let event_type = event_data.get("type").and_then(|t| t.as_str()).unwrap_or("");

                match event_type {
                    "message_start" | "content_block_start" | "ping" => {
                        if event_type == "content_block_start" {
                            let index = event_data.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                            if let Some(cb) = event_data.get("content_block") {
                                let cb_type = cb.get("type").and_then(|t| t.as_str()).unwrap_or("");
                                if cb_type == "tool_use" {
                                    let id = cb.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                    let name = cb.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                    tools_in_progress.insert(index, ToolAcc { id, name, args: String::new() });
                                }
                            }
                        }
                        continue;
                    }
                    "content_block_delta" => {
                        let index = event_data.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        if let Some(delta) = event_data.get("delta") {
                            let d_type = delta.get("type").and_then(|t| t.as_str()).unwrap_or("");
                            if d_type == "text_delta" {
                                let delta_text = delta
                                    .get("text")
                                    .and_then(|t| t.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                if !delta_text.is_empty() {
                                    yield StreamChunk {
                                        id: String::new(),
                                        model: default_model.clone(),
                                        choices: vec![StreamChoice {
                                            index: 0,
                                            delta: StreamDelta {
                                                content: Some(delta_text),
                                                role: None,
                                                tool_calls: None,
                                            },
                                            finish_reason: None,
                                        }],
                                        usage: None,
                                    };
                                }
                            } else if d_type == "input_json_delta" {
                                let partial = delta
                                    .get("partial_json")
                                    .and_then(|p| p.as_str())
                                    .unwrap_or("");
                                if let Some(acc) = tools_in_progress.get_mut(&index) {
                                    acc.args.push_str(partial);
                                }
                            } else if let Some(t) = delta.get("text").and_then(|x| x.as_str()) {
                                let delta_text = t.to_string();
                                if !delta_text.is_empty() {
                                    yield StreamChunk {
                                        id: String::new(),
                                        model: default_model.clone(),
                                        choices: vec![StreamChoice {
                                            index: 0,
                                            delta: StreamDelta {
                                                content: Some(delta_text),
                                                role: None,
                                                tool_calls: None,
                                            },
                                            finish_reason: None,
                                        }],
                                        usage: None,
                                    };
                                }
                            }
                        }
                    }
                    "content_block_stop" => {
                        let index = event_data.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        if let Some(acc) = tools_in_progress.remove(&index) {
                            if !acc.name.is_empty() {
                                yield StreamChunk {
                                    id: String::new(),
                                    model: default_model.clone(),
                                    choices: vec![StreamChoice {
                                        index: 0,
                                        delta: StreamDelta {
                                            content: None,
                                            role: None,
                                            tool_calls: Some(vec![ToolCallStreamPart {
                                                index,
                                                id: Some(acc.id.clone()),
                                                call_type: Some("function".to_string()),
                                                function: Some(FunctionStreamPart {
                                                    name: Some(acc.name.clone()),
                                                    arguments: Some(acc.args.clone()),
                                                }),
                                            }]),
                                        },
                                        finish_reason: None,
                                    }],
                                    usage: None,
                                };
                            }
                        }
                    }
                    "message_delta" => {
                        let stop_reason = event_data
                            .get("delta")
                            .and_then(|d| d.get("stop_reason"))
                            .and_then(|s| s.as_str())
                            .map(String::from);

                        if let Some(sr) = stop_reason.clone() {
                            yield StreamChunk {
                                id: String::new(),
                                model: default_model.clone(),
                                choices: vec![StreamChoice {
                                    index: 0,
                                    delta: StreamDelta::default(),
                                    finish_reason: Some(sr),
                                }],
                                usage: None,
                            };
                        }
                    }
                    "message_stop" => {
                        debug!(provider = "anthropic", "Stream complete");
                        return;
                    }
                    _ => {}
                }
            }
        };

        Ok(Box::pin(stream))
    }

    async fn list_models(&self) -> ProviderResult<Vec<String>> {
        Ok(vec![
            "claude-sonnet-4-20250514".to_string(),
            "claude-opus-4-20250514".to_string(),
            "claude-haiku-3-20250514".to_string(),
        ])
    }
}
