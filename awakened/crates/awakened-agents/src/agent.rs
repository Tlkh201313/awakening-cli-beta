use anyhow::Result;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Agent lifecycle state
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AgentState {
    Idle,
    Spawning,
    Running,
    Waiting,
    Terminating,
    Terminated,
    Error(String),
}

/// Agent metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentInfo {
    pub id: Uuid,
    pub name: String,
    pub agent_type: String,
    pub state: AgentState,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Agent error
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("Agent not found: {0}")]
    NotFound(String),

    #[error("Agent already running: {0}")]
    AlreadyRunning(String),

    #[error("Spawn failed: {0}")]
    SpawnFailed(String),

    #[error("Communication failed: {0}")]
    CommunicationFailed(String),

    #[error("Termination failed: {0}")]
    TerminationFailed(String),
}

/// Core trait for all agents
#[async_trait::async_trait]
pub trait Agent: Send + Sync {
    /// Agent name
    fn name(&self) -> &str;

    /// Agent type identifier
    fn agent_type(&self) -> &str;

    /// Spawn the agent (start execution)
    async fn spawn(&mut self) -> Result<()>;

    /// Send a message to the agent and receive response
    async fn communicate(&mut self, message: &str) -> Result<String>;

    /// Terminate the agent
    async fn terminate(&mut self) -> Result<()>;

    /// Get agent ID (stable, implementor-provided)
    fn id(&self) -> Uuid;

    /// Get agent creation time (implementor-provided, defaults to now)
    fn created_at(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now()
    }

    /// Get current state
    fn state(&self) -> AgentState;

    /// Get agent info
    fn info(&self) -> AgentInfo {
        AgentInfo {
            id: self.id(), // Use the stable ID from the implementor
            name: self.name().to_string(),
            agent_type: self.agent_type().to_string(),
            state: self.state(),
            created_at: self.created_at(),
        }
    }
}

/// Boxed trait object for dynamic agent storage
pub type BoxedAgent = Box<dyn Agent>;

/// Message exchanged between agents
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentMessage {
    pub id: Uuid,
    pub from: String,
    pub to: String,
    pub content: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl AgentMessage {
    pub fn new(from: String, to: String, content: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            from,
            to,
            content,
            timestamp: chrono::Utc::now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_state_equality() {
        assert_eq!(AgentState::Idle, AgentState::Idle);
        assert_eq!(AgentState::Running, AgentState::Running);
        assert_ne!(AgentState::Idle, AgentState::Running);
        assert_ne!(AgentState::Terminated, AgentState::Error("x".to_string()));
    }

    #[test]
    fn test_agent_info_serialization() {
        let info = AgentInfo {
            id: Uuid::new_v4(),
            name: "test-agent".to_string(),
            agent_type: "worker".to_string(),
            state: AgentState::Running,
            created_at: chrono::Utc::now(),
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("test-agent"));
        assert!(json.contains("worker"));
        let de: AgentInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(de.name, "test-agent");
        assert_eq!(de.state, AgentState::Running);
    }

    #[test]
    fn test_agent_error_display() {
        let e = AgentError::NotFound("x".to_string());
        assert_eq!(e.to_string(), "Agent not found: x");
        let e = AgentError::AlreadyRunning("y".to_string());
        assert_eq!(e.to_string(), "Agent already running: y");
        let e = AgentError::SpawnFailed("z".to_string());
        assert_eq!(e.to_string(), "Spawn failed: z");
        let e = AgentError::CommunicationFailed("w".to_string());
        assert_eq!(e.to_string(), "Communication failed: w");
        let e = AgentError::TerminationFailed("v".to_string());
        assert_eq!(e.to_string(), "Termination failed: v");
    }

    #[test]
    fn test_agent_message_new() {
        let msg = AgentMessage::new("alice".to_string(), "bob".to_string(), "hello".to_string());
        assert_eq!(msg.from, "alice");
        assert_eq!(msg.to, "bob");
        assert_eq!(msg.content, "hello");
        assert!(!msg.id.to_string().is_empty());
    }

    #[test]
    fn test_agent_message_serialization() {
        let msg = AgentMessage::new("a".to_string(), "b".to_string(), "c".to_string());
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("a"));
        assert!(json.contains("b"));
        assert!(json.contains("c"));
        let de: AgentMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(de.content, "c");
    }
}
