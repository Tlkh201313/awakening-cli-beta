use thiserror::Error;

/// Errors that can occur in the permission system.
#[derive(Debug, Error)]
pub enum PermissionError {
    /// The rule string could not be parsed.
    #[error("invalid permission rule: {0}")]
    InvalidRule(String),

    /// Failed to load a policy from storage.
    #[error("failed to load permission policy: {0}")]
    PolicyLoadFailed(String),

    /// Failed to save a policy to storage.
    #[error("failed to save permission policy: {0}")]
    PolicySaveFailed(String),

    /// The operation was denied by the permission system.
    #[error("permission denied: {tool}")]
    PermissionDenied {
        /// The tool that was denied.
        tool: String,
    },
}
