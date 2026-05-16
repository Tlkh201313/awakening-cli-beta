use crate::context::SubAgentContext;
use crate::roles::AgentRole;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

/// Lifecycle state of a subagent
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentState {
    Idle,
    Running,
    Blocked,
    Completed,
    Crashed,
}

impl std::fmt::Display for AgentState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgentState::Idle => write!(f, "Idle"),
            AgentState::Running => write!(f, "Running"),
            AgentState::Blocked => write!(f, "Blocked"),
            AgentState::Completed => write!(f, "Completed"),
            AgentState::Crashed => write!(f, "Crashed"),
        }
    }
}

/// A subagent with isolated context, tool scoping, and lifecycle management
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubAgent {
    pub id: Uuid,
    pub name: String,
    pub role: AgentRole,
    pub state: AgentState,
    pub context: SubAgentContext,
    pub allowed_tools: HashSet<String>,
    pub disallowed_tools: HashSet<String>,
    pub max_turns: usize,
    pub current_turn: usize,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub result: Option<String>,
}

impl SubAgent {
    pub fn new(
        name: String,
        role: AgentRole,
        context: SubAgentContext,
        allowed_tools: HashSet<String>,
        disallowed_tools: HashSet<String>,
        max_turns: usize,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            role,
            state: AgentState::Idle,
            context,
            allowed_tools,
            disallowed_tools,
            max_turns,
            current_turn: 0,
            started_at: None,
            finished_at: None,
            result: None,
        }
    }

    /// Whether this agent can be spawned (is idle and has turns remaining)
    pub fn can_spawn(&self) -> bool {
        self.state == AgentState::Idle && self.current_turn < self.max_turns
    }

    /// Whether this agent is currently running
    pub fn is_running(&self) -> bool {
        self.state == AgentState::Running
    }

    /// Record a turn and update state to Running if idle
    pub fn record_turn(&mut self) {
        if self.state == AgentState::Idle {
            self.started_at = Some(Utc::now());
        }
        self.current_turn += 1;
        self.state = AgentState::Running;
    }

    /// Mark the agent as completed with a result
    pub fn complete(&mut self, result: String) {
        self.state = AgentState::Completed;
        self.result = Some(result);
        self.finished_at = Some(Utc::now());
    }

    /// Mark the agent as crashed with an error
    pub fn crash(&mut self, error: String) {
        self.state = AgentState::Crashed;
        self.result = Some(format!("Crashed: {}", error));
        self.finished_at = Some(Utc::now());
    }

    /// Check if the agent has exhausted its turn budget
    pub fn is_turn_exhausted(&self) -> bool {
        self.current_turn >= self.max_turns
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_agent() -> SubAgent {
        SubAgent::new(
            "test-agent".to_string(),
            AgentRole::Reader,
            SubAgentContext::new("You are a test agent".to_string()),
            HashSet::from(["read".to_string()]),
            HashSet::new(),
            5,
        )
    }

    #[test]
    fn test_new_agent_is_idle() {
        let agent = make_agent();
        assert_eq!(agent.state, AgentState::Idle);
        assert_eq!(agent.current_turn, 0);
        assert!(agent.started_at.is_none());
        assert!(agent.finished_at.is_none());
    }

    #[test]
    fn test_can_spawn_when_idle() {
        let agent = make_agent();
        assert!(agent.can_spawn());
    }

    #[test]
    fn test_cannot_spawn_when_running() {
        let mut agent = make_agent();
        agent.record_turn();
        assert!(!agent.can_spawn());
    }

    #[test]
    fn test_cannot_spawn_when_completed() {
        let mut agent = make_agent();
        agent.complete("done".to_string());
        assert!(!agent.can_spawn());
    }

    #[test]
    fn test_cannot_spawn_when_crashed() {
        let mut agent = make_agent();
        agent.crash("oops".to_string());
        assert!(!agent.can_spawn());
    }

    #[test]
    fn test_record_turn_increments_counter() {
        let mut agent = make_agent();
        agent.record_turn();
        assert_eq!(agent.current_turn, 1);
        assert!(agent.started_at.is_some());
    }

    #[test]
    fn test_is_running_after_record_turn() {
        let mut agent = make_agent();
        agent.record_turn();
        assert!(agent.is_running());
    }

    #[test]
    fn test_complete_sets_state_and_result() {
        let mut agent = make_agent();
        agent.complete("result data".to_string());
        assert_eq!(agent.state, AgentState::Completed);
        assert_eq!(agent.result, Some("result data".to_string()));
        assert!(agent.finished_at.is_some());
    }

    #[test]
    fn test_crash_sets_state_and_error() {
        let mut agent = make_agent();
        agent.crash("segfault".to_string());
        assert_eq!(agent.state, AgentState::Crashed);
        assert!(agent.result.as_ref().unwrap().contains("segfault"));
        assert!(agent.finished_at.is_some());
    }

    #[test]
    fn test_cannot_spawn_when_turn_exhausted() {
        let mut agent = SubAgent::new(
            "limited".to_string(),
            AgentRole::Reader,
            SubAgentContext::new("test".to_string()),
            HashSet::new(),
            HashSet::new(),
            2,
        );
        agent.record_turn();
        agent.record_turn();
        assert!(agent.is_turn_exhausted());
        assert!(!agent.can_spawn());
    }

    #[test]
    fn test_state_display() {
        assert_eq!(format!("{}", AgentState::Idle), "Idle");
        assert_eq!(format!("{}", AgentState::Running), "Running");
        assert_eq!(format!("{}", AgentState::Blocked), "Blocked");
        assert_eq!(format!("{}", AgentState::Completed), "Completed");
        assert_eq!(format!("{}", AgentState::Crashed), "Crashed");
    }
}
