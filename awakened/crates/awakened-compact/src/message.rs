use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactMessage {
    pub id: Uuid,
    pub role: String,
    pub content: String,
    pub tokens: u32,
    pub is_summary: bool,
    pub created_at: DateTime<Utc>,
}

impl CompactMessage {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        let content = content.into();
        Self {
            id: Uuid::new_v4(),
            role: role.into(),
            tokens: Self::estimate_tokens(&content),
            is_summary: false,
            created_at: Utc::now(),
            content,
        }
    }

    pub fn summary(content: impl Into<String>) -> Self {
        let content = content.into();
        Self {
            id: Uuid::new_v4(),
            role: "system".to_string(),
            tokens: Self::estimate_tokens(&content),
            is_summary: true,
            created_at: Utc::now(),
            content,
        }
    }

    pub fn estimate_tokens(text: &str) -> u32 {
        text.chars().count() as u32 / 4
    }

    pub fn is_empty(&self) -> bool {
        self.content.trim().is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub messages: Vec<CompactMessage>,
}

impl Conversation {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
        }
    }

    pub fn total_tokens(&self) -> u32 {
        self.messages.iter().map(|m| m.tokens).sum()
    }

    pub fn add(&mut self, msg: CompactMessage) {
        self.messages.push(msg);
    }

    pub fn truncate(&mut self, n: usize) -> Vec<CompactMessage> {
        let n = n.min(self.messages.len());
        self.messages.drain(..n).collect()
    }

    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }
}

impl Default for Conversation {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_estimate_tokens() {
        assert_eq!(CompactMessage::estimate_tokens("hello world"), 2);
        assert_eq!(CompactMessage::estimate_tokens(""), 0);
        assert_eq!(CompactMessage::estimate_tokens("abcd"), 1);
        assert_eq!(CompactMessage::estimate_tokens("12345678"), 2);
    }

    #[test]
    fn test_is_empty() {
        let msg = CompactMessage::new("user", "");
        assert!(msg.is_empty());

        let msg = CompactMessage::new("user", "   ");
        assert!(msg.is_empty());

        let msg = CompactMessage::new("user", "hello");
        assert!(!msg.is_empty());
    }

    #[test]
    fn test_conversation_total_tokens() {
        let mut conv = Conversation::new();
        conv.add(CompactMessage::new("user", "hello world"));
        conv.add(CompactMessage::new("assistant", "hi there"));
        assert_eq!(conv.total_tokens(), 2 + 2);
    }

    #[test]
    fn test_conversation_add() {
        let mut conv = Conversation::new();
        assert_eq!(conv.message_count(), 0);
        conv.add(CompactMessage::new("user", "test"));
        assert_eq!(conv.message_count(), 1);
    }

    #[test]
    fn test_conversation_truncate() {
        let mut conv = Conversation::new();
        conv.add(CompactMessage::new("user", "msg1"));
        conv.add(CompactMessage::new("assistant", "msg2"));
        conv.add(CompactMessage::new("user", "msg3"));

        let removed = conv.truncate(2);
        assert_eq!(removed.len(), 2);
        assert_eq!(conv.message_count(), 1);
    }

    #[test]
    fn test_conversation_truncate_more_than_exists() {
        let mut conv = Conversation::new();
        conv.add(CompactMessage::new("user", "msg1"));

        let removed = conv.truncate(5);
        assert_eq!(removed.len(), 1);
        assert!(conv.is_empty());
    }

    #[test]
    fn test_summary_message() {
        let msg = CompactMessage::summary("summarized content");
        assert!(msg.is_summary);
        assert_eq!(msg.role, "system");
        assert!(!msg.is_empty());
    }
}
