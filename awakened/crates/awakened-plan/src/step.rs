use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::PlanError;

/// State of an individual plan step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepState {
    Pending,
    InProgress,
    Completed,
    Skipped,
    Failed,
}

/// Complexity estimate for a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Complexity {
    Low,
    Medium,
    High,
}

/// A single step within a plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    pub id: Uuid,
    pub description: String,
    pub state: StepState,
    pub tools_needed: Vec<String>,
    pub files_affected: Vec<String>,
    pub estimated_complexity: Complexity,
    pub failure_reason: Option<String>,
}

impl PlanStep {
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            description: description.into(),
            state: StepState::Pending,
            tools_needed: Vec::new(),
            files_affected: Vec::new(),
            estimated_complexity: Complexity::Medium,
            failure_reason: None,
        }
    }

    pub fn with_complexity(mut self, complexity: Complexity) -> Self {
        self.estimated_complexity = complexity;
        self
    }

    pub fn with_tools(mut self, tools: Vec<String>) -> Self {
        self.tools_needed = tools;
        self
    }

    pub fn with_files(mut self, files: Vec<String>) -> Self {
        self.files_affected = files;
        self
    }

    pub fn start(&mut self) -> Result<(), PlanError> {
        match self.state {
            StepState::Pending => {
                self.state = StepState::InProgress;
                Ok(())
            }
            _ => Err(PlanError::invalid_transition(
                format!("{:?}", self.state),
                "InProgress",
            )),
        }
    }

    pub fn complete(&mut self) -> Result<(), PlanError> {
        match self.state {
            StepState::InProgress => {
                self.state = StepState::Completed;
                Ok(())
            }
            _ => Err(PlanError::invalid_transition(
                format!("{:?}", self.state),
                "Completed",
            )),
        }
    }

    pub fn skip(&mut self) -> Result<(), PlanError> {
        match self.state {
            StepState::Pending | StepState::InProgress => {
                self.state = StepState::Skipped;
                Ok(())
            }
            _ => Err(PlanError::invalid_transition(
                format!("{:?}", self.state),
                "Skipped",
            )),
        }
    }

    pub fn fail(&mut self, reason: impl Into<String>) -> Result<(), PlanError> {
        match self.state {
            StepState::InProgress => {
                self.state = StepState::Failed;
                self.failure_reason = Some(reason.into());
                Ok(())
            }
            _ => Err(PlanError::invalid_transition(
                format!("{:?}", self.state),
                "Failed",
            )),
        }
    }

    pub fn is_pending(&self) -> bool {
        self.state == StepState::Pending
    }

    pub fn is_completed(&self) -> bool {
        self.state == StepState::Completed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_step_is_pending() {
        let step = PlanStep::new("do something");
        assert_eq!(step.state, StepState::Pending);
        assert!(step.is_pending());
        assert!(!step.is_completed());
    }

    #[test]
    fn test_step_start() {
        let mut step = PlanStep::new("do something");
        assert!(step.start().is_ok());
        assert_eq!(step.state, StepState::InProgress);
    }

    #[test]
    fn test_step_complete() {
        let mut step = PlanStep::new("do something");
        step.start().unwrap();
        assert!(step.complete().is_ok());
        assert_eq!(step.state, StepState::Completed);
        assert!(step.is_completed());
    }

    #[test]
    fn test_step_skip_from_pending() {
        let mut step = PlanStep::new("do something");
        assert!(step.skip().is_ok());
        assert_eq!(step.state, StepState::Skipped);
    }

    #[test]
    fn test_step_skip_from_in_progress() {
        let mut step = PlanStep::new("do something");
        step.start().unwrap();
        assert!(step.skip().is_ok());
        assert_eq!(step.state, StepState::Skipped);
    }

    #[test]
    fn test_step_fail() {
        let mut step = PlanStep::new("do something");
        step.start().unwrap();
        assert!(step.fail("something broke").is_ok());
        assert_eq!(step.state, StepState::Failed);
        assert_eq!(step.failure_reason.as_deref(), Some("something broke"));
    }

    #[test]
    fn test_cannot_complete_from_pending() {
        let mut step = PlanStep::new("do something");
        let result = step.complete();
        assert!(result.is_err());
    }

    #[test]
    fn test_cannot_start_from_completed() {
        let mut step = PlanStep::new("do something");
        step.start().unwrap();
        step.complete().unwrap();
        let result = step.start();
        assert!(result.is_err());
    }

    #[test]
    fn test_cannot_fail_from_pending() {
        let mut step = PlanStep::new("do something");
        let result = step.fail("nope");
        assert!(result.is_err());
    }

    #[test]
    fn test_builder_patterns() {
        let step = PlanStep::new("complex step")
            .with_complexity(Complexity::High)
            .with_tools(vec!["bash".into(), "read".into()])
            .with_files(vec!["src/main.rs".into()]);

        assert_eq!(step.estimated_complexity, Complexity::High);
        assert_eq!(step.tools_needed, vec!["bash", "read"]);
        assert_eq!(step.files_affected, vec!["src/main.rs"]);
    }

    #[test]
    fn test_serialize_deserialize() {
        let step = PlanStep::new("test step").with_complexity(Complexity::Low);
        let serialized = serde_json::to_string(&step).unwrap();
        let deserialized: PlanStep = serde_json::from_str(&serialized).unwrap();
        assert_eq!(step.id, deserialized.id);
        assert_eq!(step.description, deserialized.description);
        assert_eq!(step.state, deserialized.state);
    }
}
