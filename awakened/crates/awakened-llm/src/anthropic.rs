use async_stream::try_stream;
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::Client;
use std::env;

use crate::error::{LlmError, LlmResult};
use crate::provider::Provider;
use crate::types::{ChatRequest, ChatResponse, StreamChunk, UsageInfo};

pub struct AnthropicProvider {
    client: Client,
    api_key: String,
}

impl AnthropicProvider {
    pub fn new(api_key: Option<String>) -> LlmResult<Self> {
        let key = api_key
            .or_else(|| env::var("ANTHROPIC_API_KEY").ok())
            .ok_or_else(|| LlmError::InvalidApiKey {
                message: "Anthropic API key required (set ANTHROPIC_API_KEY or pass explicitly)".to_string(),
            })?;

        Ok(Self {
            client: Client::new(),
            api_key: key,
        })
    }

    fn map_error(&self, status: u16, body: &str) -> LlmError {
        match status {
            401 => LlmError::InvalidApiKey {
                message: body.to_string(),
            },
            429 => {
                let retry_after = serde_json::from_str::<serde_json::Value>(body)
                    .ok()
                    .and_then(|v| v["error"]["retry_after"].as_u64())
                    .unwrap_or(60);
                LlmError::RateLimit { retry_after }
            }
            404 => LlmError::ModelNotFound {
                model: "unknown".to_string(),
            },
            _ => LlmError::ApiError {
                status,
                message: body.to_string(),
            },
        }
    }
}

impl Provider for AnthropicProvider {
    fn name(&self) -> &str {
        "anthropic"
    }

    async fn chat(&self, request: ChatRequest) -> LlmResult<ChatResponse> {
        let url = "https://api.anthropic.com/v1/messages";
        let body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| {
                let role = match m.role {
                    crate::types::MessageRole::System => "system",
                    crate::types::MessageRole::User => "user",
                    crate::types::MessageRole::Assistant => "assistant",
                };
                serde_json::json!({ "role": role, "content": m.content })
            }).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens.unwrap_or(4096),
            "temperature": request.temperature.unwrap_or(1.0),
            "stream": false,
        });

        let response = self
            .client
            .post(url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&body)
            .send()
            .await?;

        let status = response.status().as_u16();

        if !response.status().is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(self.map_error(status, &error_body));
        }

        let json: serde_json::Value = response.json().await?;

        let content = json["content"]
            .as_array()
            .and_then(|arr| arr.first())
            .and_then(|block| block["text"].as_str())
            .unwrap_or("")
            .to_string();

        let usage = json["usage"].as_object().map(|u| UsageInfo {
            prompt_tokens: u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            completion_tokens: u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            total_tokens: u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32
                + u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        });

        Ok(ChatResponse {
            id: json["id"].as_str().unwrap_or("").to_string(),
            model: json["model"].as_str().unwrap_or("").to_string(),
            content,
            usage,
        })
    }

    fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> LlmResult<BoxStream<'static, LlmResult<StreamChunk>>> {
        let client = self.client.clone();
        let api_key = self.api_key.clone();
        let model = request.model.clone();

        let body = serde_json::json!({
            "model": model,
            "messages": request.messages.iter().map(|m| {
                let role = match m.role {
                    crate::types::MessageRole::System => "system",
                    crate::types::MessageRole::User => "user",
                    crate::types::MessageRole::Assistant => "assistant",
                };
                serde_json::json!({ "role": role, "content": m.content })
            }).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens.unwrap_or(4096),
            "temperature": request.temperature.unwrap_or(1.0),
            "stream": true,
        });

        let stream = try_stream! {
            let mut stream = client
                .post("https://api.anthropic.com/v1/messages")
                .header("x-api-key", &api_key)
                .header("anthropic-version", "2023-06-01")
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(LlmError::HttpError)?
                .bytes_stream();

            let mut buffer = String::new();

            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(LlmError::HttpError)?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));

                let old_buffer = std::mem::take(&mut buffer);
                let mut lines = old_buffer.split('\n').collect::<Vec<_>>();
                if !lines.is_empty() {
                    buffer = lines.pop().unwrap_or("").to_string();
                }

                for line in lines {
                    let line = line.trim();
                    if let Some(data) = line.strip_prefix("data: ") {
                        if data == "[DONE]" {
                            yield StreamChunk { content: String::new(), done: true };
                            return;
                        }

                        if let Ok(json) = serde_json::from_str::<serde_json::Value>(data) {
                            if json["type"].as_str() == Some("content_block_delta") {
                                if let Some(text) = json["delta"]["text"].as_str() {
                                    yield StreamChunk { content: text.to_string(), done: false };
                                }
                            } else if json["type"].as_str() == Some("message_stop") {
                                yield StreamChunk { content: String::new(), done: true };
                                return;
                            }
                        }
                    }
                }
            }
        };

        Ok(Box::pin(stream))
    }

    async fn list_models(&self) -> LlmResult<Vec<String>> {
        let response = self
            .client
            .get("https://api.anthropic.com/v1/models")
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(self.map_error(status, &body));
        }

        let json: serde_json::Value = response.json().await?;
        let models = json
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["id"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        Ok(models)
    }
}
