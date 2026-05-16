use serde::{Deserialize, Serialize};
use uuid::Uuid;

use awakened_memory::Session;

/// Server-managed session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerSession {
    pub id: Uuid,
    pub session: Session,
    pub client_id: Option<String>,
    pub message_log: Vec<MessageEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageEntry {
    pub role: String,
    pub content: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl ServerSession {
    pub fn new(name: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            session: Session::new(name),
            client_id: None,
            message_log: Vec::new(),
        }
    }

    pub fn add_message(&mut self, role: String, content: String) {
        self.message_log.push(MessageEntry {
            role,
            content,
            timestamp: chrono::Utc::now(),
        });
        self.session.increment_messages();
    }

    pub fn get_context(&self) -> String {
        self.message_log
            .iter()
            .map(|m| format!("{}: {}", m.role, m.content))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_session() {
        let s = ServerSession::new("test".to_string());
        assert_eq!(s.session.name, "test");
        assert!(s.client_id.is_none());
        assert!(s.message_log.is_empty());
        assert_eq!(s.session.message_count, 0);
    }

    #[test]
    fn test_add_message() {
        let mut s = ServerSession::new("s1".to_string());
        s.add_message("user".to_string(), "hello".to_string());
        assert_eq!(s.session.message_count, 1);
        assert_eq!(s.message_log.len(), 1);
        assert_eq!(s.message_log[0].role, "user");
        assert_eq!(s.message_log[0].content, "hello");
    }

    #[test]
    fn test_add_multiple_messages() {
        let mut s = ServerSession::new("s1".to_string());
        s.add_message("user".to_string(), "hi".to_string());
        s.add_message("assistant".to_string(), "hello".to_string());
        assert_eq!(s.session.message_count, 2);
        assert_eq!(s.message_log.len(), 2);
        assert_eq!(s.message_log[1].role, "assistant");
    }

    #[test]
    fn test_get_context() {
        let mut s = ServerSession::new("s1".to_string());
        s.add_message("user".to_string(), "q".to_string());
        s.add_message("assistant".to_string(), "a".to_string());
        let ctx = s.get_context();
        assert!(ctx.contains("user: q"));
        assert!(ctx.contains("assistant: a"));
    }

    #[test]
    fn test_session_id_unique() {
        let s1 = ServerSession::new("a".to_string());
        let s2 = ServerSession::new("a".to_string());
        assert_ne!(s1.id, s2.id);
    }

    #[test]
    fn test_message_entry_serialization() {
        let entry = MessageEntry {
            role: "user".to_string(),
            content: "hello".to_string(),
            timestamp: chrono::Utc::now(),
        };
        let json = serde_json::to_string(&entry).unwrap();
        assert!(json.contains("user"));
        assert!(json.contains("hello"));
    }

    #[test]
    fn test_server_session_serialization() {
        let mut s = ServerSession::new("test".to_string());
        s.add_message("user".to_string(), "hi".to_string());
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("test"));
        assert!(json.contains("hi"));
    }
}
