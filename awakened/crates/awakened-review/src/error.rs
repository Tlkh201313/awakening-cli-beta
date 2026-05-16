use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReviewError {
    #[error("File not found: {0}")]
    FileNotFound(String),

    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("Scan failed: {0}")]
    ScanFailed(String),

    #[error("Invalid target: {0}")]
    InvalidTarget(String),
}
