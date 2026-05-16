/// Core error types
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("Runtime not initialized")]
    NotInitialized,

    #[error("Turn failed: {0}")]
    TurnFailed(String),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Memory error: {0}")]
    MemoryError(String),

    #[error("Tool error: {0}")]
    ToolError(String),

    #[error("Agent error: {0}")]
    AgentError(String),

    #[error("Runtime error: {0}")]
    RuntimeError(String),

    #[error("Internal error: {0}")]
    Internal(#[from] anyhow::Error),
}

pub type CoreResult<T> = std::result::Result<T, CoreError>;
