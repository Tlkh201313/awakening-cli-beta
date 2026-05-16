use thiserror::Error;

#[derive(Error, Debug)]
pub enum AutoMemError {
    #[error("Failed to load memory store: {0}")]
    StoreLoadFailed(String),

    #[error("Failed to save memory store: {0}")]
    SaveFailed(String),

    #[error("Memory entry not found: {0}")]
    EntryNotFound(String),

    #[error("Search failed: {0}")]
    SearchFailed(String),
}
