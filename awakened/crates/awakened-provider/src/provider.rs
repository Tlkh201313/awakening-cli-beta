use futures::stream::BoxStream;

use crate::error::ProviderResult;
use crate::types::{ChatRequest, ChatResponse, StreamChunk};

#[async_trait::async_trait]
pub trait Provider: Send + Sync {
    fn name(&self) -> &str;

    fn default_model(&self) -> &str;

    async fn chat(&self, request: ChatRequest) -> ProviderResult<ChatResponse>;

    async fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> ProviderResult<BoxStream<'static, ProviderResult<StreamChunk>>>;

    async fn list_models(&self) -> ProviderResult<Vec<String>>;
}
