use reqwest;

#[derive(Debug, thiserror::Error)]
pub enum WebError {
    #[error("HTTP request failed: {0}")]
    HttpError(#[from] reqwest::Error),

    #[error("Failed to parse response: {0}")]
    ParseError(String),

    #[error("Request timed out")]
    Timeout,

    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Content type rejected: {0}")]
    ContentTypeRejected(String),

    #[error("Domain blocked by filter: {0}")]
    DomainBlocked(String),
}
