use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors that can occur during plan operations.
#[derive(Debug, Error)]
pub enum PlanError {
    #[error("Plan not found: {0}")]
    PlanNotFound(String),

    #[error("Step not found at index: {0}")]
    StepNotFound(usize),

    #[error("Invalid state transition from {from:?} to {to:?}")]
    InvalidStateTransition {
        from: StateLabel,
        to: StateLabel,
    },

    #[error("Plan must be approved before execution")]
    PlanNotApproved,

    #[error("Cannot modify plan while in {0} mode")]
    ModeConflict(String),
}

/// Opaque state label for error messages (avoids cross-type coupling).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateLabel(pub String);

impl StateLabel {
    pub fn new(s: impl Into<String>) -> Self {
        StateLabel(s.into())
    }
}

impl PlanError {
    pub fn invalid_transition(from: impl Into<String>, to: impl Into<String>) -> Self {
        PlanError::InvalidStateTransition {
            from: StateLabel::new(from),
            to: StateLabel::new(to),
        }
    }
}
