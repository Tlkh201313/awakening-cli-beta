use async_stream::try_stream;
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::Client;
use std::env;

use crate::error::{LlmError, LlmResult};
use crate::provider::Provider;
use crate::types::{ChatRequest, ChatResponse, StreamChunk, UsageInfo};

pub struct OpenAIProvider {
    client: Client,
    api_key: String,
    base_url: String,
}

impl OpenAIProvider {
    pub fn new(api_key: Option<String>) -> LlmResult<Self> {
        let key = api_key
            .or_else(|| env::var("OPENAI_API_KEY").ok())
            .ok_or_else(|| LlmError::InvalidApiKey {
                message: "OpenAI API key required (set OPENAI_API_KEY or pass explicitly)".to_string(),
            })?;

        Ok(Self {
            client: Client::new(),
            api_key: key,
            base_url: "https://api.openai.com/v1".to_string(),
        })
    }

    pub fn with_base_url(mut self, base_url: String) -> Self {
        self.base_url = base_url;
        self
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

impl Provider for OpenAIProvider {
    fn name(&self) -> &str {
        "openai"
    }

    async fn chat(&self, request: ChatRequest) -> LlmResult<ChatResponse> {
        let url = format!("{}/chat/completions", self.base_url);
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
            "max_tokens": request.max_tokens,
            "temperature": request.temperature,
            "stream": false,
        });

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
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

        let content = json["choices"]
            .as_array()
            .and_then(|arr| arr.first())
            .and_then(|choice| choice["message"]["content"].as_str())
            .unwrap_or("")
            .to_string();

        let usage = json["usage"].as_object().map(|u| UsageInfo {
            prompt_tokens: u.get("prompt_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            completion_tokens: u
                .get("completion_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32,
            total_tokens: u.get("total_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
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
        let base_url = self.base_url.clone();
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
            "max_tokens": request.max_tokens,
            "temperature": request.temperature,
            "stream": true,
        });

        let stream = try_stream! {
            let url = format!("{}/chat/completions", base_url);
            let mut stream = client
                .post(&url)
                .header("Authorization", format!("Bearer {}", api_key))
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
                            if let Some(content) = json["choices"]
                                .as_array()
                                .and_then(|arr| arr.first())
                                .and_then(|choice| choice["delta"]["content"].as_str())
                            {
                                yield StreamChunk { content: content.to_string(), done: false };
                            }
                        }
                    }
                }
            }

            yield StreamChunk { content: String::new(), done: true };
        };

        Ok(Box::pin(stream))
    }

    async fn list_models(&self) -> LlmResult<Vec<String>> {
        let response = self
            .client
            .get(format!("{}/models", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(self.map_error(status, &body));
        }

        let json: serde_json::Value = response.json().await?;
        let models = json["data"]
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
