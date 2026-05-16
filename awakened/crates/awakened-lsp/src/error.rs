use thiserror::Error;

#[derive(Debug, Error)]
pub enum LspError {
    #[error("LSP server not ready")]
    ServerNotReady,

    #[error("LSP request failed: {0}")]
    RequestFailed(String),

    #[error("LSP server crashed: {0}")]
    ServerCrashed(String),

    #[error("LSP client not initialized")]
    NotInitialized,

    #[error("LSP request timed out")]
    Timeout,
}
