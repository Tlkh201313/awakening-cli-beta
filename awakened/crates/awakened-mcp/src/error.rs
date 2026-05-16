use thiserror::Error;

#[derive(Error, Debug)]
pub enum McpError {
    #[error("MCP connection failed: {0}")]
    ConnectionFailed(String),

    #[error("MCP server error: {0}")]
    ServerError(String),

    #[error("Tool execution failed: {0}")]
    ToolExecutionFailed(String),

    #[error("Config error: {0}")]
    ConfigError(String),

    #[error("Serialization error: {0}")]
    SerializeError(#[from] serde_json::Error),

    #[error("Server not found: {0}")]
    ServerNotFound(String),

    #[error("Transport error: {0}")]
    TransportError(String),
}

pub type McpResult<T> = Result<T, McpError>;
