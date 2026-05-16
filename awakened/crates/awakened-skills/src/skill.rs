use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Skill execution state
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SkillState {
    Inactive,
    Activating,
    Active,
    Executing,
    Completed,
    Failed(String),
}

/// Context passed to skill execution.
/// All fields (String, HashMap<String, Value>) are Send + Sync,
/// so SkillContext is automatically Send + Sync.
pub struct SkillContext {
    pub session_id: String,
    pub input: String,
    pub metadata: HashMap<String, serde_json::Value>,
}

impl SkillContext {
    pub fn new(session_id: String, input: String) -> Self {
        // Compile-time assertion: SkillContext must be Send + Sync
        const _: () = {
            const fn assert_send_sync<T: Send + Sync>() {}
            assert_send_sync::<SkillContext>();
        };
        Self {
            session_id,
            input,
            metadata: HashMap::new(),
        }
    }

    pub fn with_metadata(mut self, key: &str, value: serde_json::Value) -> Self {
        self.metadata.insert(key.to_string(), value);
        self
    }
}

/// Skill execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillResult {
    pub success: bool,
    pub output: String,
    pub state: SkillState,
    pub metadata: serde_json::Value,
}

impl SkillResult {
    pub fn success(output: impl Into<String>) -> Self {
        Self {
            success: true,
            output: output.into(),
            state: SkillState::Completed,
            metadata: serde_json::json!({}),
        }
    }

    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            success: false,
            output: String::new(),
            state: SkillState::Failed(error.into()),
            metadata: serde_json::json!({}),
        }
    }
}

/// Skill execution error
#[derive(Debug, thiserror::Error)]
pub enum SkillError {
    #[error("Skill not found: {0}")]
    NotFound(String),

    #[error("Skill activation failed: {0}")]
    ActivationFailed(String),

    #[error("Execution failed: {0}")]
    ExecutionFailed(String),

    #[error("Skill already active: {0}")]
    AlreadyActive(String),
}

/// Core trait for all skills
#[async_trait::async_trait]
pub trait Skill: Send + Sync {
    /// Skill name (unique identifier)
    fn name(&self) -> &str;

    /// Human-readable description
    fn description(&self) -> &str;

    /// Activate the skill (one-time setup)
    async fn activate(&self, ctx: &SkillContext) -> Result<()>;

    /// Execute the skill with given context
    async fn execute(&self, ctx: &SkillContext) -> Result<SkillResult>;

    /// Check if this skill should be auto-activated for given input
    fn should_activate(&self, _input: &str) -> bool {
        false
    }
}

/// Boxed trait object for dynamic skill storage
pub type BoxedSkill = Box<dyn Skill>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_state_equality() {
        assert_eq!(SkillState::Inactive, SkillState::Inactive);
        assert_eq!(SkillState::Active, SkillState::Active);
        assert_ne!(SkillState::Inactive, SkillState::Active);
    }

    #[test]
    fn test_skill_result_success() {
        let r = SkillResult::success("output");
        assert!(r.success);
        assert_eq!(r.output, "output");
        assert_eq!(r.state, SkillState::Completed);
    }

    #[test]
    fn test_skill_result_failed() {
        let r = SkillResult::failed("error msg");
        assert!(!r.success);
        assert!(r.output.is_empty());
        assert_eq!(r.state, SkillState::Failed("error msg".to_string()));
    }

    #[test]
    fn test_skill_result_serialization() {
        let r = SkillResult::success("data");
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("data"));
        let de: SkillResult = serde_json::from_str(&json).unwrap();
        assert!(de.success);
    }

    #[test]
    fn test_skill_context_new() {
        let ctx = SkillContext::new("sid".to_string(), "input".to_string());
        assert_eq!(ctx.session_id, "sid");
        assert_eq!(ctx.input, "input");
        assert!(ctx.metadata.is_empty());
    }

    #[test]
    fn test_skill_context_with_metadata() {
        let ctx = SkillContext::new("sid".to_string(), "in".to_string())
            .with_metadata("key", serde_json::json!("val"));
        assert_eq!(ctx.metadata.get("key").unwrap().as_str().unwrap(), "val");
    }

    #[test]
    fn test_skill_context_send_sync() {
        // Compile-time assertion: SkillContext must be Send + Sync
        const _: () = {
            const fn assert_send_sync<T: Send + Sync>() {}
            assert_send_sync::<SkillContext>();
        };
    }

    #[test]
    fn test_skill_error_display() {
        let e = SkillError::NotFound("x".to_string());
        assert_eq!(e.to_string(), "Skill not found: x");
        let e = SkillError::ActivationFailed("y".to_string());
        assert_eq!(e.to_string(), "Skill activation failed: y");
        let e = SkillError::ExecutionFailed("z".to_string());
        assert_eq!(e.to_string(), "Execution failed: z");
        let e = SkillError::AlreadyActive("w".to_string());
        assert_eq!(e.to_string(), "Skill already active: w");
    }
}
