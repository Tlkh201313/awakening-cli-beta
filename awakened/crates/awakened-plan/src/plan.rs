use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::PlanError;
use crate::step::PlanStep;

/// Lifecycle state of a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanState {
    Draft,
    Approved,
    InProgress,
    Completed,
    Rejected,
}

/// A structured plan containing ordered steps.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub steps: Vec<PlanStep>,
    pub state: PlanState,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Plan {
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            description: description.into(),
            steps: Vec::new(),
            state: PlanState::Draft,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn add_step(&mut self, step: PlanStep) {
        self.steps.push(step);
        self.updated_at = Utc::now();
    }

    pub fn remove_step(&mut self, index: usize) -> Result<PlanStep, PlanError> {
        if index >= self.steps.len() {
            return Err(PlanError::StepNotFound(index));
        }
        let step = self.steps.remove(index);
        self.updated_at = Utc::now();
        Ok(step)
    }

    pub fn approve(&mut self) -> Result<(), PlanError> {
        match self.state {
            PlanState::Draft | PlanState::Rejected => {
                self.state = PlanState::Approved;
                self.updated_at = Utc::now();
                Ok(())
            }
            _ => Err(PlanError::invalid_transition(
                format!("{:?}", self.state),
                "Approved",
            )),
        }
    }

    pub fn reject(&mut self) -> Result<(), PlanError> {
        match self.state {
            PlanState::Draft | PlanState::Approved => {
                self.state = PlanState::Rejected;
                self.updated_at = Utc::now();
                Ok(())
            }
            _ => Err(PlanError::invalid_transition(
                format!("{:?}", self.state),
                "Rejected",
            )),
        }
    }

    pub fn start(&mut self) -> Result<(), PlanError> {
        match self.state {
            PlanState::Approved => {
                self.state = PlanState::InProgress;
                self.updated_at = Utc::now();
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
            PlanState::InProgress => {
                self.state = PlanState::Completed;
                self.updated_at = Utc::now();
                Ok(())
            }
            _ => Err(PlanError::invalid_transition(
                format!("{:?}", self.state),
                "Completed",
            )),
        }
    }

    /// Progress from 0.0 to 1.0 based on completed steps.
    pub fn progress(&self) -> f32 {
        if self.steps.is_empty() {
            return 0.0;
        }
        let completed = self
            .steps
            .iter()
            .filter(|s| s.is_completed())
            .count() as f32;
        completed / self.steps.len() as f32
    }

    /// Returns the first pending step, if any.
    pub fn next_pending_step(&self) -> Option<&PlanStep> {
        self.steps.iter().find(|s| s.is_pending())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_step(desc: &str) -> PlanStep {
        PlanStep::new(desc)
    }

    #[test]
    fn test_new_plan_is_draft() {
        let plan = Plan::new("Test", "Desc");
        assert_eq!(plan.state, PlanState::Draft);
        assert!(plan.steps.is_empty());
    }

    #[test]
    fn test_add_and_remove_step() {
        let mut plan = Plan::new("Test", "Desc");
        plan.add_step(make_step("step 1"));
        plan.add_step(make_step("step 2"));
        assert_eq!(plan.steps.len(), 2);

        let removed = plan.remove_step(0).unwrap();
        assert_eq!(removed.description, "step 1");
        assert_eq!(plan.steps.len(), 1);
    }

    #[test]
    fn test_remove_step_invalid_index() {
        let mut plan = Plan::new("Test", "Desc");
        let result = plan.remove_step(0);
        assert!(matches!(result, Err(PlanError::StepNotFound(0))));
    }

    #[test]
    fn test_state_transitions_draft_to_approved() {
        let mut plan = Plan::new("Test", "Desc");
        assert!(plan.approve().is_ok());
        assert_eq!(plan.state, PlanState::Approved);
    }

    #[test]
    fn test_state_transitions_approved_to_in_progress() {
        let mut plan = Plan::new("Test", "Desc");
        plan.approve().unwrap();
        assert!(plan.start().is_ok());
        assert_eq!(plan.state, PlanState::InProgress);
    }

    #[test]
    fn test_state_transitions_in_progress_to_completed() {
        let mut plan = Plan::new("Test", "Desc");
        plan.approve().unwrap();
        plan.start().unwrap();
        assert!(plan.complete().is_ok());
        assert_eq!(plan.state, PlanState::Completed);
    }

    #[test]
    fn test_cannot_start_without_approval() {
        let mut plan = Plan::new("Test", "Desc");
        assert!(plan.start().is_err());
    }

    #[test]
    fn test_cannot_complete_without_start() {
        let mut plan = Plan::new("Test", "Desc");
        plan.approve().unwrap();
        assert!(plan.complete().is_err());
    }

    #[test]
    fn test_reject_from_draft() {
        let mut plan = Plan::new("Test", "Desc");
        assert!(plan.reject().is_ok());
        assert_eq!(plan.state, PlanState::Rejected);
    }

    #[test]
    fn test_reject_from_approved() {
        let mut plan = Plan::new("Test", "Desc");
        plan.approve().unwrap();
        assert!(plan.reject().is_ok());
        assert_eq!(plan.state, PlanState::Rejected);
    }

    #[test]
    fn test_progress_calculation() {
        let mut plan = Plan::new("Test", "Desc");
        let mut s1 = make_step("a");
        let mut s2 = make_step("b");
        let s3 = make_step("c");
        s1.start().unwrap();
        s1.complete().unwrap();
        s2.start().unwrap();
        s2.complete().unwrap();
        plan.add_step(s1);
        plan.add_step(s2);
        plan.add_step(s3);

        let progress = plan.progress();
        assert!((progress - 2.0 / 3.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_progress_empty_plan() {
        let plan = Plan::new("Test", "Desc");
        assert_eq!(plan.progress(), 0.0);
    }

    #[test]
    fn test_next_pending_step() {
        let mut plan = Plan::new("Test", "Desc");
        let mut s1 = make_step("done");
        s1.start().unwrap();
        s1.complete().unwrap();
        plan.add_step(s1);
        plan.add_step(make_step("pending"));

        let next = plan.next_pending_step().unwrap();
        assert_eq!(next.description, "pending");
    }

    #[test]
    fn test_no_pending_step() {
        let mut plan = Plan::new("Test", "Desc");
        let mut s1 = make_step("done");
        s1.start().unwrap();
        s1.complete().unwrap();
        plan.add_step(s1);

        assert!(plan.next_pending_step().is_none());
    }

    #[test]
    fn test_updated_at_changes_on_mutate() {
        let mut plan = Plan::new("Test", "Desc");
        let before = plan.updated_at;
        std::thread::sleep(std::time::Duration::from_millis(10));
        plan.add_step(make_step("step"));
        assert!(plan.updated_at > before);
    }
}
