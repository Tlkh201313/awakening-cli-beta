use async_stream::try_stream;
use futures::stream::BoxStream;
use reqwest::Client;
use tracing::debug;

use crate::error::{ProviderError, ProviderResult};
use crate::provider::Provider;
use crate::types::{ChatRequest, ChatResponse, MessageRole, StreamChunk};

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

        let messages: Vec<serde_json::Value> = request
            .messages
            .into_iter()
            .filter(|m| m.role != MessageRole::System)
            .map(|m| {
                let mut obj = serde_json::Map::new();
                obj.insert(
                    "role".to_string(),
                    serde_json::Value::String(match m.role {
                        MessageRole::User => "user".to_string(),
                        MessageRole::Assistant => "assistant".to_string(),
                        MessageRole::Tool => "user".to_string(),
                        MessageRole::System => "system".to_string(),
                    }),
                );
                obj.insert("content".to_string(), serde_json::Value::String(m.content));
                serde_json::Value::Object(obj)
            })
            .collect();

        let mut body = serde_json::Map::new();
        body.insert(
            "model".to_string(),
            serde_json::Value::String(model.clone()),
        );
        body.insert("messages".to_string(), serde_json::Value::Array(messages));

        if let Some(system) = system_message {
            body.insert("system".to_string(), serde_json::Value::String(system));
        }

        if let Some(temp) = request.temperature {
            body.insert(
                "temperature".to_string(),
                serde_json::Value::Number(
                    serde_json::Number::from_f64(temp)
                        .unwrap_or(serde_json::Number::from_f64(1.0).unwrap()),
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

        let content = resp_json
            .get("content")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();

        let id = resp_json
            .get("id")
            .and_then(|id| id.as_str())
            .unwrap_or("")
            .to_string();

        let model = resp_json
            .get("model")
            .and_then(|m| m.as_str())
            .unwrap_or(&self.default_model)
            .to_string();

        let usage = resp_json.get("usage").map(|u| crate::types::UsageInfo {
            prompt_tokens: u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            completion_tokens: u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            total_tokens: u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32
                + u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        });

        let response = ChatResponse {
            id,
            model,
            choices: vec![crate::types::Choice {
                index: 0,
                message: crate::types::Message {
                    role: MessageRole::Assistant,
                    content,
                    tool_calls: None,
                    tool_call_id: None,
                },
                finish_reason: resp_json
                    .get("stop_reason")
                    .and_then(|s| s.as_str())
                    .map(String::from),
            }],
            usage,
        };

        Ok(response)
    }

    async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> ProviderResult<BoxStream<'static, ProviderResult<StreamChunk>>> {
        let url = "https://api.anthropic.com/v1/messages";

        let system_message = request
            .messages
            .iter()
            .find(|m| m.role == MessageRole::System)
            .map(|m| m.content.clone());

        let messages: Vec<serde_json::Value> = request
            .messages
            .into_iter()
            .filter(|m| m.role != MessageRole::System)
            .map(|m| {
                let mut obj = serde_json::Map::new();
                obj.insert(
                    "role".to_string(),
                    serde_json::Value::String(match m.role {
                        MessageRole::User => "user".to_string(),
                        MessageRole::Assistant => "assistant".to_string(),
                        MessageRole::Tool => "user".to_string(),
                        MessageRole::System => "system".to_string(),
                    }),
                );
                obj.insert("content".to_string(), serde_json::Value::String(m.content));
                serde_json::Value::Object(obj)
            })
            .collect();

        let mut body = serde_json::Map::new();
        body.insert(
            "model".to_string(),
            serde_json::Value::String(request.model),
        );
        body.insert("messages".to_string(), serde_json::Value::Array(messages));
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
        let stream = try_stream! {
            let text = resp.text().await.map_err(|e| ProviderError::StreamError(e.to_string()))?;
            let events: Vec<&str> = text.split("\n\n").collect();
            for event in events {
                let event = event.trim();
                if event.is_empty() {
                    continue;
                }
                for line in event.lines() {
                    let line = line.trim();
                    if let Some(data) = line.strip_prefix("data: ") {
                        let event_data: serde_json::Value = serde_json::from_str(data)
                            .map_err(|e| ProviderError::StreamError(format!("Failed to parse SSE: {}", e)))?;

                        let event_type = event_data.get("type").and_then(|t| t.as_str()).unwrap_or("");

                        if event_type == "message_start" || event_type == "content_block_start" {
                            continue;
                        }

                        if event_type == "content_block_delta" {
                            let delta_text = event_data
                                .get("delta")
                                .and_then(|d| d.get("text"))
                                .and_then(|t| t.as_str())
                                .unwrap_or("")
                                .to_string();

                            let model = event_data
                                .get("model")
                                .and_then(|m| m.as_str())
                                .unwrap_or(&default_model)
                                .to_string();

                            yield StreamChunk {
                                id: "".to_string(),
                                model,
                                choices: vec![crate::types::StreamChoice {
                                    index: 0,
                                    delta: crate::types::Message {
                                        role: MessageRole::Assistant,
                                        content: delta_text,
                                        tool_calls: None,
                                        tool_call_id: None,
                                    },
                                    finish_reason: None,
                                }],
                                usage: None,
                            };
                        }

                        if event_type == "message_delta" {
                            let stop_reason = event_data
                                .get("delta")
                                .and_then(|d| d.get("stop_reason"))
                                .and_then(|s| s.as_str())
                                .map(String::from);

                            let model = event_data
                                .get("model")
                                .and_then(|m| m.as_str())
                                .unwrap_or(&default_model)
                                .to_string();

                            yield StreamChunk {
                                id: "".to_string(),
                                model,
                                choices: vec![crate::types::StreamChoice {
                                    index: 0,
                                    delta: crate::types::Message {
                                        role: MessageRole::Assistant,
                                        content: String::new(),
                                        tool_calls: None,
                                        tool_call_id: None,
                                    },
                                    finish_reason: stop_reason,
                                }],
                                usage: None,
                            };
                        }

                        if event_type == "message_stop" {
                            debug!(provider = "anthropic", "Stream complete");
                            return;
                        }
                    }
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
