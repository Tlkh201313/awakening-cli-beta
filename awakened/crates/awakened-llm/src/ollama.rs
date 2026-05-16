use async_stream::try_stream;
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::Client;

use crate::error::{LlmError, LlmResult};
use crate::provider::Provider;
use crate::types::{ChatRequest, ChatResponse, StreamChunk, UsageInfo};

pub struct OllamaProvider {
    client: Client,
    base_url: String,
}

impl OllamaProvider {
    pub fn new(base_url: Option<String>) -> Self {
        let url = base_url.unwrap_or_else(|| "http://localhost:11434".to_string());

        Self {
            client: Client::new(),
            base_url: url,
        }
    }

    fn map_error(&self, status: u16, body: &str) -> LlmError {
        match status {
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

impl Provider for OllamaProvider {
    fn name(&self) -> &str {
        "ollama"
    }

    async fn chat(&self, request: ChatRequest) -> LlmResult<ChatResponse> {
        let url = format!("{}/api/chat", self.base_url);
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
            "stream": false,
            "options": {
                "num_predict": request.max_tokens,
                "temperature": request.temperature,
            }
        });

        let response = self
            .client
            .post(&url)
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

        let content = json["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let usage = json["prompt_eval_count"].as_u64().map(|prompt_tokens| {
            let completion_tokens = json["eval_count"].as_u64().unwrap_or(0);
            UsageInfo {
                prompt_tokens: prompt_tokens as u32,
                completion_tokens: completion_tokens as u32,
                total_tokens: (prompt_tokens + completion_tokens) as u32,
            }
        });

        Ok(ChatResponse {
            id: json["created_at"]
                .as_str()
                .unwrap_or("")
                .to_string(),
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
            "stream": true,
            "options": {
                "num_predict": request.max_tokens,
                "temperature": request.temperature,
            }
        });

        let stream = try_stream! {
            let url = format!("{}/api/chat", base_url);
            let mut stream = client
                .post(&url)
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
                    if line.is_empty() {
                        continue;
                    }

                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(line) {
                        let done = json["done"].as_bool().unwrap_or(false);
                        let content = json["message"]["content"]
                            .as_str()
                            .unwrap_or("")
                            .to_string();

                        yield StreamChunk { content, done };

                        if done {
                            return;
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
            .get(format!("{}/api/tags", self.base_url))
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(self.map_error(status, &body));
        }

        let json: serde_json::Value = response.json().await?;
        let models = json["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["name"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        Ok(models)
    }
}
