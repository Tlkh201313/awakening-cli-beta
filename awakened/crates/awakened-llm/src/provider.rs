use futures::stream::BoxStream;
use crate::types::{ChatRequest, ChatResponse, StreamChunk};
use crate::error::LlmResult;

#[allow(async_fn_in_trait)]
pub trait Provider: Send + Sync {
    fn name(&self) -> &str;
    async fn chat(&self, request: ChatRequest) -> LlmResult<ChatResponse>;
    fn chat_stream(&self, request: ChatRequest) -> LlmResult<BoxStream<'static, LlmResult<StreamChunk>>>;
    async fn list_models(&self) -> LlmResult<Vec<String>>;
}
