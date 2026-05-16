use thiserror::Error;

#[derive(Error, Debug)]
pub enum LlmError {
    #[error("HTTP request failed: {0}")]
    HttpError(#[from] reqwest::Error),

    #[error("Rate limit exceeded. Retry after {retry_after}s")]
    RateLimit { retry_after: u64 },

    #[error("Invalid API key: {message}")]
    InvalidApiKey { message: String },

    #[error("Model not found: {model}")]
    ModelNotFound { model: String },

    #[error("Request timed out after {timeout}s")]
    Timeout { timeout: u64 },

    #[error("API error {status}: {message}")]
    ApiError { status: u16, message: String },

    #[error("Stream error: {0}")]
    StreamError(String),

    #[error("Serialization error: {0}")]
    SerializeError(#[from] serde_json::Error),
}

pub type LlmResult<T> = std::result::Result<T, LlmError>;
