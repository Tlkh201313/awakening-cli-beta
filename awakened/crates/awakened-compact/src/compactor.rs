use serde::{Deserialize, Serialize};

use crate::error::CompactError;
use crate::message::{CompactMessage, Conversation};
use crate::summary::Summarizer;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionConfig {
    pub max_tokens: u32,
    pub max_messages: usize,
    pub keep_recent: usize,
    pub summary_threshold: u32,
}

impl Default for CompactionConfig {
    fn default() -> Self {
        Self {
            max_tokens: 100_000,
            max_messages: 200,
            keep_recent: 20,
            summary_threshold: 80_000,
        }
    }
}

impl CompactionConfig {
    pub fn validate(&self) -> Result<(), CompactError> {
        if self.max_tokens == 0 {
            return Err(CompactError::InvalidConfig(
                "max_tokens must be greater than 0".to_string(),
            ));
        }
        if self.max_messages == 0 {
            return Err(CompactError::InvalidConfig(
                "max_messages must be greater than 0".to_string(),
            ));
        }
        if self.keep_recent == 0 {
            return Err(CompactError::InvalidConfig(
                "keep_recent must be greater than 0".to_string(),
            ));
        }
        if self.keep_recent > self.max_messages {
            return Err(CompactError::InvalidConfig(
                "keep_recent cannot exceed max_messages".to_string(),
            ));
        }
        if self.summary_threshold >= self.max_tokens {
            return Err(CompactError::InvalidConfig(
                "summary_threshold must be less than max_tokens".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionResult {
    pub summary: String,
    pub kept_messages: Vec<CompactMessage>,
    pub removed_count: usize,
    pub tokens_saved: u32,
}

#[derive(Debug)]
pub struct ContextCompactor {
    pub config: CompactionConfig,
}

impl ContextCompactor {
    pub fn new(config: CompactionConfig) -> Result<Self, CompactError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn needs_compaction(&self, conversation: &Conversation) -> bool {
        if conversation.is_empty() {
            return false;
        }
        conversation.total_tokens() > self.config.summary_threshold
            || conversation.message_count() > self.config.max_messages
    }

    pub fn compact(&self, conversation: &Conversation) -> Result<CompactionResult, CompactError> {
        if conversation.is_empty() {
            return Err(CompactError::EmptyConversation);
        }

        let messages = &conversation.messages;
        let total = messages.len();

        if total == 0 {
            return Err(CompactError::EmptyConversation);
        }

        let keep_recent = self.config.keep_recent.min(total);
        let split_point = total.saturating_sub(keep_recent);

        let system_messages: Vec<&CompactMessage> = messages
            .iter()
            .filter(|m| m.role == "system" && !m.is_summary)
            .collect();

        let older_messages: Vec<&CompactMessage> = messages[..split_point]
            .iter()
            .filter(|m| m.role != "system" || m.is_summary)
            .collect();

        let kept_messages: Vec<CompactMessage> = if split_point < total {
            messages[split_point..].to_vec()
        } else {
            Vec::new()
        };

        let _tokens_before_summary: u32 = older_messages.iter().map(|m| m.tokens).sum();

        let summary = if older_messages.is_empty() {
            String::new()
        } else {
            let summarizer = Summarizer::new();
            summarizer.summarize(&older_messages)
        };

        let mut final_messages: Vec<CompactMessage> = Vec::new();

        for sys_msg in system_messages {
            final_messages.push(sys_msg.clone());
        }

        if !summary.is_empty() {
            final_messages.push(CompactMessage::summary(&summary));
        }

        final_messages.extend(kept_messages);

        let tokens_after: u32 = final_messages.iter().map(|m| m.tokens).sum();
        let tokens_saved = conversation.total_tokens().saturating_sub(tokens_after);
        let removed_count = older_messages.len();

        Ok(CompactionResult {
            summary,
            kept_messages: final_messages,
            removed_count,
            tokens_saved,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_conversation(messages: Vec<(&str, &str)>) -> Conversation {
        let mut conv = Conversation::new();
        for (role, content) in messages {
            conv.add(CompactMessage::new(role, content));
        }
        conv
    }

    #[test]
    fn test_config_default() {
        let config = CompactionConfig::default();
        assert_eq!(config.max_tokens, 100_000);
        assert_eq!(config.max_messages, 200);
        assert_eq!(config.keep_recent, 20);
        assert_eq!(config.summary_threshold, 80_000);
    }

    #[test]
    fn test_config_validate_ok() {
        let config = CompactionConfig::default();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_config_validate_max_tokens_zero() {
        let config = CompactionConfig {
            max_tokens: 0,
            ..CompactionConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_validate_keep_recent_exceeds_max() {
        let config = CompactionConfig {
            keep_recent: 300,
            max_messages: 200,
            ..CompactionConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_validate_threshold_exceeds_max_tokens() {
        let config = CompactionConfig {
            summary_threshold: 200_000,
            max_tokens: 100_000,
            ..CompactionConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_needs_compaction_by_tokens() {
        let config = CompactionConfig {
            summary_threshold: 100,
            ..CompactionConfig::default()
        };
        let compactor = ContextCompactor::new(config).unwrap();

        let mut conv = Conversation::new();
        conv.add(CompactMessage::new("user", "x".repeat(500)));
        assert!(compactor.needs_compaction(&conv));
    }

    #[test]
    fn test_needs_compaction_by_message_count() {
        let config = CompactionConfig {
            max_messages: 5,
            keep_recent: 2,
            ..CompactionConfig::default()
        };
        let compactor = ContextCompactor::new(config).unwrap();

        let mut conv = Conversation::new();
        for i in 0..10 {
            conv.add(CompactMessage::new("user", format!("msg{}", i)));
        }
        assert!(compactor.needs_compaction(&conv));
    }

    #[test]
    fn test_needs_compaction_false_when_under_threshold() {
        let config = CompactionConfig::default();
        let compactor = ContextCompactor::new(config).unwrap();

        let conv = make_conversation(vec![("user", "hello")]);
        assert!(!compactor.needs_compaction(&conv));
    }

    #[test]
    fn test_needs_compaction_empty_conversation() {
        let config = CompactionConfig::default();
        let compactor = ContextCompactor::new(config).unwrap();

        let conv = Conversation::new();
        assert!(!compactor.needs_compaction(&conv));
    }

    #[test]
    fn test_compact_empty_conversation_error() {
        let config = CompactionConfig::default();
        let compactor = ContextCompactor::new(config).unwrap();

        let conv = Conversation::new();
        let result = compactor.compact(&conv);
        assert!(result.is_err());
    }

    #[test]
    fn test_compact_keeps_recent_messages() {
        let config = CompactionConfig {
            keep_recent: 3,
            summary_threshold: 0,
            ..CompactionConfig::default()
        };
        let compactor = ContextCompactor::new(config).unwrap();

        let conv = make_conversation(vec![
            ("user", "msg1"),
            ("assistant", "msg2"),
            ("user", "msg3"),
            ("assistant", "msg4"),
            ("user", "msg5"),
        ]);

        let result = compactor.compact(&conv).unwrap();
        assert_eq!(result.kept_messages.len(), 4);
        assert_eq!(result.removed_count, 2);
    }

    #[test]
    fn test_compact_preserves_system_messages() {
        let config = CompactionConfig {
            keep_recent: 2,
            summary_threshold: 0,
            ..CompactionConfig::default()
        };
        let compactor = ContextCompactor::new(config).unwrap();

        let mut conv = Conversation::new();
        conv.add(CompactMessage::new("system", "You are a helpful assistant"));
        conv.add(CompactMessage::new("user", "old msg1"));
        conv.add(CompactMessage::new("user", "old msg2"));
        conv.add(CompactMessage::new("assistant", "recent reply"));
        conv.add(CompactMessage::new("user", "recent msg"));

        let result = compactor.compact(&conv).unwrap();

        let has_system = result
            .kept_messages
            .iter()
            .any(|m| m.role == "system" && !m.is_summary);
        assert!(has_system);
    }

    #[test]
    fn test_compact_generates_summary() {
        let config = CompactionConfig {
            keep_recent: 2,
            summary_threshold: 0,
            ..CompactionConfig::default()
        };
        let compactor = ContextCompactor::new(config).unwrap();

        let conv = make_conversation(vec![
            ("user", "let's edit main.rs to fix the bug in the authentication module"),
            ("assistant", "I modified src/main.rs to add the token validation and updated the user model to include role-based access control"),
            ("user", "now fix the bug in the database layer and ensure all connections are properly closed"),
            ("assistant", "recent reply about the database changes and connection pool settings"),
            ("user", "recent msg"),
        ]);

        let result = compactor.compact(&conv).unwrap();
        assert!(!result.summary.is_empty());
        // Compaction occurred - older messages were summarized
        assert!(result.removed_count > 0);
    }

    #[test]
    fn test_compactor_new_validates_config() {
        let config = CompactionConfig {
            max_tokens: 0,
            ..CompactionConfig::default()
        };
        assert!(ContextCompactor::new(config).is_err());
    }
}
