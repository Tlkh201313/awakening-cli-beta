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
