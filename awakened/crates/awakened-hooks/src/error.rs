use thiserror::Error;

#[derive(Error, Debug)]
pub enum HookError {
    #[error("hook not found: {0}")]
    HookNotFound(String),

    #[error("execution timed out after {0}s")]
    ExecutionTimeout(u64),

    #[error("command failed: {0}")]
    CommandFailed(String),

    #[error("HTTP request failed: {0}")]
    HttpRequestFailed(String),

    #[error("failed to load config: {0}")]
    ConfigLoadFailed(String),

    #[error("failed to save config: {0}")]
    ConfigSaveFailed(String),

    #[error("invalid hook type: {0}")]
    InvalidHookType(String),
}
