use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Specialized role for a subagent, determining its capabilities and tool access
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentRole {
    /// Creates plans, read-only access to codebase
    Planner,
    /// Reads and explores the codebase
    Reader,
    /// Analyzes problems and designs solutions
    Reasoner,
    /// Writes code and runs commands
    Executor,
    /// Reviews diffs and security concerns
    Reviewer,
}

impl std::fmt::Display for AgentRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgentRole::Planner => write!(f, "Planner"),
            AgentRole::Reader => write!(f, "Reader"),
            AgentRole::Reasoner => write!(f, "Reasoner"),
            AgentRole::Executor => write!(f, "Executor"),
            AgentRole::Reviewer => write!(f, "Reviewer"),
        }
    }
}

impl AgentRole {
    /// Returns the default allowed and disallowed tool sets for this role
    pub fn default_tools(&self) -> (HashSet<String>, HashSet<String>) {
        match self {
            AgentRole::Planner => (
                HashSet::from([
                    "read".to_string(),
                    "glob".to_string(),
                    "grep".to_string(),
                    "websearch".to_string(),
                ]),
                HashSet::from([
                    "write".to_string(),
                    "bash".to_string(),
                    "edit".to_string(),
                ]),
            ),
            AgentRole::Reader => (
                HashSet::from([
                    "read".to_string(),
                    "glob".to_string(),
                    "grep".to_string(),
                ]),
                HashSet::from([
                    "write".to_string(),
                    "bash".to_string(),
                    "edit".to_string(),
                ]),
            ),
            AgentRole::Reasoner => (
                HashSet::from([
                    "read".to_string(),
                    "glob".to_string(),
                    "grep".to_string(),
                    "websearch".to_string(),
                ]),
                HashSet::from([
                    "write".to_string(),
                    "bash".to_string(),
                    "edit".to_string(),
                ]),
            ),
            AgentRole::Executor => (
                HashSet::from([
                    "read".to_string(),
                    "write".to_string(),
                    "edit".to_string(),
                    "bash".to_string(),
                    "glob".to_string(),
                    "grep".to_string(),
                ]),
                HashSet::new(),
            ),
            AgentRole::Reviewer => (
                HashSet::from([
                    "read".to_string(),
                    "glob".to_string(),
                    "grep".to_string(),
                ]),
                HashSet::from([
                    "write".to_string(),
                    "bash".to_string(),
                    "edit".to_string(),
                ]),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_planner_is_read_only() {
        let (allowed, disallowed) = AgentRole::Planner.default_tools();
        assert!(allowed.contains("read"));
        assert!(disallowed.contains("write"));
        assert!(disallowed.contains("bash"));
        assert!(disallowed.contains("edit"));
    }

    #[test]
    fn test_reader_is_read_only() {
        let (allowed, disallowed) = AgentRole::Reader.default_tools();
        assert!(allowed.contains("read"));
        assert!(allowed.contains("glob"));
        assert!(allowed.contains("grep"));
        assert!(disallowed.contains("write"));
        assert!(disallowed.contains("bash"));
    }

    #[test]
    fn test_reasoner_is_read_only() {
        let (allowed, disallowed) = AgentRole::Reasoner.default_tools();
        assert!(allowed.contains("read"));
        assert!(allowed.contains("websearch"));
        assert!(disallowed.contains("write"));
        assert!(disallowed.contains("bash"));
    }

    #[test]
    fn test_executor_has_write_and_bash() {
        let (allowed, disallowed) = AgentRole::Executor.default_tools();
        assert!(allowed.contains("read"));
        assert!(allowed.contains("write"));
        assert!(allowed.contains("edit"));
        assert!(allowed.contains("bash"));
        assert!(disallowed.is_empty());
    }

    #[test]
    fn test_reviewer_is_read_only() {
        let (allowed, disallowed) = AgentRole::Reviewer.default_tools();
        assert!(allowed.contains("read"));
        assert!(disallowed.contains("write"));
        assert!(disallowed.contains("bash"));
        assert!(disallowed.contains("edit"));
    }

    #[test]
    fn test_role_display() {
        assert_eq!(format!("{}", AgentRole::Planner), "Planner");
        assert_eq!(format!("{}", AgentRole::Reader), "Reader");
        assert_eq!(format!("{}", AgentRole::Reasoner), "Reasoner");
        assert_eq!(format!("{}", AgentRole::Executor), "Executor");
        assert_eq!(format!("{}", AgentRole::Reviewer), "Reviewer");
    }
}
