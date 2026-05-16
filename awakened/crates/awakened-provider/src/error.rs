use thiserror::Error;

#[derive(Error, Debug)]
pub enum ProviderError {
    #[error("HTTP request failed: {0}")]
    HttpError(#[from] reqwest::Error),

    #[error("Rate limited, retry after {0:?}")]
    RateLimit(Option<std::time::Duration>),

    #[error("Invalid API key")]
    InvalidApiKey,

    #[error("Model not found: {0}")]
    ModelNotFound(String),

    #[error("Request timed out")]
    Timeout,

    #[error("API error: {status} {message}")]
    ApiError { status: u16, message: String },

    #[error("Stream error: {0}")]
    StreamError(String),

    #[error("Serialization error: {0}")]
    SerializeError(#[from] serde_json::Error),

    #[error("Provider not found: {0}")]
    ProviderNotFound(String),
}

pub type ProviderResult<T> = Result<T, ProviderError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = ProviderError::InvalidApiKey;
        assert_eq!(format!("{}", err), "Invalid API key");

        let err = ProviderError::ModelNotFound("gpt-5".to_string());
        assert_eq!(format!("{}", err), "Model not found: gpt-5");

        let err = ProviderError::ProviderNotFound("unknown".to_string());
        assert_eq!(format!("{}", err), "Provider not found: unknown");
    }

    #[test]
    fn test_error_from_serde() {
        let serde_err = serde_json::from_str::<serde_json::Value>("invalid").unwrap_err();
        let err: ProviderError = ProviderError::from(serde_err);
        assert!(matches!(err, ProviderError::SerializeError(_)));
    }
}
