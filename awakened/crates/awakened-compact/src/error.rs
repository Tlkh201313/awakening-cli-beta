use thiserror::Error;

#[derive(Error, Debug)]
pub enum CompactError {
    #[error("compaction failed: {0}")]
    CompactionFailed(String),

    #[error("invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("conversation is empty")]
    EmptyConversation,
}
