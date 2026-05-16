use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Session states
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SessionState {
    /// Session is active and processing
    Active,
    /// Session is paused
    Paused,
    /// Session has completed
    Completed,
    /// Session encountered an error
    Error(String),
}

/// A conversation session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub name: String,
    pub state: SessionState,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub message_count: usize,
    pub metadata: serde_json::Value,
}

impl Session {
    pub fn new(name: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name,
            state: SessionState::Active,
            created_at: now,
            updated_at: now,
            message_count: 0,
            metadata: serde_json::json!({}),
        }
    }

    pub fn pause(&mut self) {
        self.state = SessionState::Paused;
        self.updated_at = Utc::now();
    }

    pub fn resume(&mut self) {
        self.state = SessionState::Active;
        self.updated_at = Utc::now();
    }

    pub fn complete(&mut self) {
        self.state = SessionState::Completed;
        self.updated_at = Utc::now();
    }

    pub fn error(&mut self, message: String) {
        self.state = SessionState::Error(message);
        self.updated_at = Utc::now();
    }

    pub fn increment_messages(&mut self) {
        self.message_count += 1;
        self.updated_at = Utc::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_creation() {
        let session = Session::new("test session".to_string());
        assert_eq!(session.name, "test session");
        assert_eq!(session.state, SessionState::Active);
        assert_eq!(session.message_count, 0);
    }

    #[test]
    fn test_session_state_transitions() {
        let mut session = Session::new("test".to_string());
        assert_eq!(session.state, SessionState::Active);

        session.pause();
        assert_eq!(session.state, SessionState::Paused);

        session.resume();
        assert_eq!(session.state, SessionState::Active);

        session.complete();
        assert_eq!(session.state, SessionState::Completed);

        session.error("something broke".to_string());
        assert_eq!(
            session.state,
            SessionState::Error("something broke".to_string())
        );
    }

    #[test]
    fn test_session_increment_messages() {
        let mut session = Session::new("test".to_string());
        assert_eq!(session.message_count, 0);
        session.increment_messages();
        assert_eq!(session.message_count, 1);
        session.increment_messages();
        assert_eq!(session.message_count, 2);
    }

    #[test]
    fn test_session_serialization() {
        let session = Session::new("test".to_string());
        let json = serde_json::to_string(&session).unwrap();
        let loaded: Session = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.name, "test");
        assert_eq!(loaded.message_count, 0);
    }
}
