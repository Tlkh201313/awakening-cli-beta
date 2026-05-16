use thiserror::Error;

#[derive(Error, Debug)]
pub enum SwarmError {
    #[error("Swarm not found: {0}")]
    SwarmNotFound(String),

    #[error("Agent not found: {0}")]
    AgentNotFound(String),

    #[error("File conflict detected: {file} edited by {editor}")]
    FileConflict { file: String, editor: String },

    #[error("Message delivery failed: {0}")]
    MessageDeliveryFailed(String),

    #[error("Plan error: {0}")]
    PlanError(String),
}

pub type SwarmResult<T> = Result<T, SwarmError>;
