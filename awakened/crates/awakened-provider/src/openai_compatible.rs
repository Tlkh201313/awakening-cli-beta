use std::collections::HashMap;

use async_stream::try_stream;
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::Client;
use tracing::debug;

use crate::error::{ProviderError, ProviderResult};
use crate::provider::Provider;
use crate::sse::{data_payload_from_sse_event, events_from_byte_stream};
use crate::types::{ChatRequest, ChatResponse, StreamChunk};

pub struct OpenAiCompatibleProvider {
    client: Client,
    base_url: String,
    api_key: Option<String>,
    default_model: String,
    name: String,
    extra_headers: HashMap<String, String>,
}

impl OpenAiCompatibleProvider {
    pub fn new(
        name: impl Into<String>,
        base_url: impl Into<String>,
        api_key: Option<String>,
        default_model: impl Into<String>,
    ) -> Self {
        Self {
            client: Client::new(),
            base_url: base_url.into(),
            api_key,
            default_model: default_model.into(),
            name: name.into(),
            extra_headers: HashMap::new(),
        }
    }

    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.extra_headers.insert(key.into(), value.into());
        self
    }

    fn map_error(&self, status: u16, body: &str) -> ProviderError {
        match status {
            401 => ProviderError::InvalidApiKey,
            404 => ProviderError::ModelNotFound(self.default_model.clone()),
            429 => {
                let retry_after = None;
                ProviderError::RateLimit(retry_after)
            }
            _ => ProviderError::ApiError {
                status,
                message: body.to_string(),
            },
        }
    }
}

#[async_trait::async_trait]
impl Provider for OpenAiCompatibleProvider {
    fn name(&self) -> &str {
        &self.name
    }

    fn default_model(&self) -> &str {
        &self.default_model
    }

    async fn chat(&self, request: ChatRequest) -> ProviderResult<ChatResponse> {
        let url = format!("{}/chat/completions", self.base_url);
        let mut req_builder = self.client.post(&url).json(&request);

        if let Some(ref key) = self.api_key {
            req_builder = req_builder.bearer_auth(key);
        }

        for (key, value) in &self.extra_headers {
            req_builder = req_builder.header(key, value);
        }

        let resp = req_builder.send().await?;
        let status = resp.status().as_u16();

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(self.map_error(status, &body));
        }

        let response: ChatResponse = resp.json().await?;
        Ok(response)
    }

    async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> ProviderResult<BoxStream<'static, ProviderResult<StreamChunk>>> {
        let request = request.with_stream(true);
        let url = format!("{}/chat/completions", self.base_url);
        let mut req_builder = self.client.post(&url).json(&request);

        if let Some(ref key) = self.api_key {
            req_builder = req_builder.bearer_auth(key);
        }

        for (key, value) in &self.extra_headers {
            req_builder = req_builder.header(key, value);
        }

        let resp = req_builder.send().await?;
        let status = resp.status().as_u16();

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(self.map_error(status, &body));
        }

        let name = self.name.clone();
        let byte_stream = resp.bytes_stream();
        let sse = events_from_byte_stream(byte_stream);

        let stream = try_stream! {
            futures::pin_mut!(sse);
            while let Some(ev) = sse.next().await {
                let raw = ev.map_err(|e| ProviderError::StreamError(e))?;
                let payload = match data_payload_from_sse_event(&raw) {
                    Some(p) => p,
                    None => continue,
                };
                let data = payload.trim();
                if data == "[DONE]" {
                    debug!(provider = %name, "Stream complete");
                    return;
                }
                let chunk: StreamChunk = serde_json::from_str(data)
                    .map_err(|e| ProviderError::StreamError(format!("Failed to parse SSE chunk: {}", e)))?;
                yield chunk;
            }
        };

        Ok(Box::pin(stream))
    }

    async fn list_models(&self) -> ProviderResult<Vec<String>> {
        let url = format!("{}/models", self.base_url);
        let mut req_builder = self.client.get(&url);

        if let Some(ref key) = self.api_key {
            req_builder = req_builder.bearer_auth(key);
        }

        for (key, value) in &self.extra_headers {
            req_builder = req_builder.header(key, value);
        }

        let resp = req_builder.send().await?;
        let status = resp.status().as_u16();

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(self.map_error(status, &body));
        }

        let body: serde_json::Value = resp.json().await?;
        let models = body
            .get("data")
            .and_then(|d| d.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m.get("id").and_then(|id| id.as_str()).map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        Ok(models)
    }
}
