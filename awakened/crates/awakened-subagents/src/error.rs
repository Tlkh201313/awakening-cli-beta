use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors that can occur during subagent operations
#[derive(Debug, Error, Serialize, Deserialize)]
pub enum SubAgentError {
    #[error("Agent not found: {0}")]
    AgentNotFound(String),

    #[error("Maximum concurrent agents exceeded: limit={0}")]
    MaxAgentsExceeded(usize),

    #[error("Invalid state transition: {0}")]
    InvalidState(String),

    #[error("Message delivery failed: {0}")]
    MessageDeliveryFailed(String),

    #[error("Spawn failed: {0}")]
    SpawnFailed(String),
}
