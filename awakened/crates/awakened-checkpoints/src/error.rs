use thiserror::Error;

#[derive(Debug, Error)]
pub enum CheckpointError {
    #[error("Checkpoint not found: {0}")]
    NotFound(String),

    #[error("Failed to save checkpoint: {0}")]
    SaveFailed(String),

    #[error("Failed to restore checkpoint: {0}")]
    RestoreFailed(String),

    #[error("Directory not found: {0}")]
    DirectoryNotFound(String),

    #[error("Hash mismatch for file {path}: expected {expected}, got {actual}")]
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },
}
