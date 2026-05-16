use serde::{Deserialize, Serialize};

use crate::compactor::{CompactionConfig, ContextCompactor};
use crate::message::Conversation;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInput {
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutput {
    pub success: bool,
    pub data: serde_json::Value,
    pub error: Option<String>,
}

pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn execute(&self, input: &ToolInput, conversation: &Conversation) -> ToolOutput;
}

#[derive(Debug)]
pub struct CompactContextTool {
    pub compactor: ContextCompactor,
}

impl CompactContextTool {
    pub fn new(compactor: ContextCompactor) -> Self {
        Self { compactor }
    }
}

impl Tool for CompactContextTool {
    fn name(&self) -> &str {
        "compact_context"
    }

    fn description(&self) -> &str {
        "Triggers context compaction. Summarizes older messages and keeps recent ones to reduce token usage."
    }

    fn execute(&self, _input: &ToolInput, conversation: &Conversation) -> ToolOutput {
        if !self.compactor.needs_compaction(conversation) {
            return ToolOutput {
                success: true,
                data: serde_json::json!({
                    "compacted": false,
                    "reason": "compaction not needed",
                    "total_tokens": conversation.total_tokens(),
                    "message_count": conversation.message_count(),
                }),
                error: None,
            };
        }

        match self.compactor.compact(conversation) {
            Ok(result) => ToolOutput {
                success: true,
                data: serde_json::json!({
                    "compacted": true,
                    "summary": result.summary,
                    "kept_messages": result.kept_messages.len(),
                    "removed_count": result.removed_count,
                    "tokens_saved": result.tokens_saved,
                }),
                error: None,
            },
            Err(e) => ToolOutput {
                success: false,
                data: serde_json::json!({}),
                error: Some(e.to_string()),
            },
        }
    }
}

#[derive(Debug)]
pub struct GetContextInfoTool;

impl Tool for GetContextInfoTool {
    fn name(&self) -> &str {
        "get_context_info"
    }

    fn description(&self) -> &str {
        "Returns current context information including token count, message count, and compaction status."
    }

    fn execute(&self, _input: &ToolInput, conversation: &Conversation) -> ToolOutput {
        ToolOutput {
            success: true,
            data: serde_json::json!({
                "total_tokens": conversation.total_tokens(),
                "message_count": conversation.message_count(),
                "is_empty": conversation.is_empty(),
                "compaction_needed": false,
            }),
            error: None,
        }
    }
}

#[derive(Debug)]
pub struct SetCompactionConfigTool {
    pub current_config: CompactionConfig,
}

impl SetCompactionConfigTool {
    pub fn new(current_config: CompactionConfig) -> Self {
        Self { current_config }
    }
}

impl Tool for SetCompactionConfigTool {
    fn name(&self) -> &str {
        "set_compaction_config"
    }

    fn description(&self) -> &str {
        "Updates compaction configuration parameters: max_tokens, max_messages, keep_recent, summary_threshold."
    }

    fn execute(&self, input: &ToolInput, _conversation: &Conversation) -> ToolOutput {
        let params = &input.params;

        let mut new_config = self.current_config.clone();

        if let Some(max_tokens) = params.get("max_tokens").and_then(|v| v.as_u64()) {
            new_config.max_tokens = max_tokens as u32;
        }
        if let Some(max_messages) = params.get("max_messages").and_then(|v| v.as_u64()) {
            new_config.max_messages = max_messages as usize;
        }
        if let Some(keep_recent) = params.get("keep_recent").and_then(|v| v.as_u64()) {
            new_config.keep_recent = keep_recent as usize;
        }
        if let Some(summary_threshold) = params.get("summary_threshold").and_then(|v| v.as_u64()) {
            new_config.summary_threshold = summary_threshold as u32;
        }

        match new_config.validate() {
            Ok(()) => ToolOutput {
                success: true,
                data: serde_json::json!({
                    "max_tokens": new_config.max_tokens,
                    "max_messages": new_config.max_messages,
                    "keep_recent": new_config.keep_recent,
                    "summary_threshold": new_config.summary_threshold,
                }),
                error: None,
            },
            Err(e) => ToolOutput {
                success: false,
                data: serde_json::json!({}),
                error: Some(e.to_string()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::CompactMessage;

    #[test]
    fn test_compact_context_tool_no_compaction_needed() {
        let config = CompactionConfig::default();
        let compactor = ContextCompactor::new(config).unwrap();
        let tool = CompactContextTool::new(compactor);

        let conv = Conversation::new();
        let input = ToolInput {
            params: serde_json::json!({}),
        };
        let output = tool.execute(&input, &conv);

        assert!(output.success);
        assert!(!output.data["compacted"].as_bool().unwrap());
    }

    #[test]
    fn test_compact_context_tool_triggers_compaction() {
        let config = CompactionConfig {
            keep_recent: 2,
            summary_threshold: 0,
            ..CompactionConfig::default()
        };
        let compactor = ContextCompactor::new(config).unwrap();
        let tool = CompactContextTool::new(compactor);

        let mut conv = Conversation::new();
        conv.add(CompactMessage::new(
            "user",
            "old message one about editing the authentication module in src/auth.rs",
        ));
        conv.add(CompactMessage::new("user", "old message two about fixing the database connection pool and retry logic in src/db.rs"));
        conv.add(CompactMessage::new("user", "recent msg"));

        let input = ToolInput {
            params: serde_json::json!({}),
        };
        let output = tool.execute(&input, &conv);

        assert!(output.success);
        assert!(output.data["compacted"].as_bool().unwrap());
        assert!(output.data["removed_count"].as_u64().unwrap() > 0);
    }

    #[test]
    fn test_get_context_info_tool() {
        let tool = GetContextInfoTool;

        let mut conv = Conversation::new();
        conv.add(CompactMessage::new("user", "hello"));
        conv.add(CompactMessage::new("assistant", "hi"));

        let input = ToolInput {
            params: serde_json::json!({}),
        };
        let output = tool.execute(&input, &conv);

        assert!(output.success);
        assert_eq!(output.data["message_count"].as_u64().unwrap(), 2);
        assert!(!output.data["is_empty"].as_bool().unwrap());
    }

    #[test]
    fn test_get_context_info_empty() {
        let tool = GetContextInfoTool;
        let conv = Conversation::new();

        let input = ToolInput {
            params: serde_json::json!({}),
        };
        let output = tool.execute(&input, &conv);

        assert!(output.success);
        assert!(output.data["is_empty"].as_bool().unwrap());
        assert_eq!(output.data["total_tokens"].as_u64().unwrap(), 0);
    }

    #[test]
    fn test_set_compaction_config_tool_update_all() {
        let tool = SetCompactionConfigTool::new(CompactionConfig::default());

        let input = ToolInput {
            params: serde_json::json!({
                "max_tokens": 50000,
                "max_messages": 100,
                "keep_recent": 10,
                "summary_threshold": 40000,
            }),
        };
        let output = tool.execute(&input, &Conversation::new());

        assert!(output.success);
        assert_eq!(output.data["max_tokens"].as_u64().unwrap(), 50000);
        assert_eq!(output.data["max_messages"].as_u64().unwrap(), 100);
        assert_eq!(output.data["keep_recent"].as_u64().unwrap(), 10);
        assert_eq!(output.data["summary_threshold"].as_u64().unwrap(), 40000);
    }

    #[test]
    fn test_set_compaction_config_tool_update_partial() {
        let tool = SetCompactionConfigTool::new(CompactionConfig::default());

        let input = ToolInput {
            params: serde_json::json!({
                "max_tokens": 200000,
            }),
        };
        let output = tool.execute(&input, &Conversation::new());

        assert!(output.success);
        assert_eq!(output.data["max_tokens"].as_u64().unwrap(), 200000);
        assert_eq!(output.data["max_messages"].as_u64().unwrap(), 200);
    }

    #[test]
    fn test_set_compaction_config_tool_invalid() {
        let tool = SetCompactionConfigTool::new(CompactionConfig::default());

        let input = ToolInput {
            params: serde_json::json!({
                "max_tokens": 0,
            }),
        };
        let output = tool.execute(&input, &Conversation::new());

        assert!(!output.success);
        assert!(output.error.is_some());
    }

    #[test]
    fn test_tool_names() {
        let config = CompactionConfig::default();
        let compactor = ContextCompactor::new(config).unwrap();
        let compact_tool = CompactContextTool::new(compactor);
        let info_tool = GetContextInfoTool;
        let config_tool = SetCompactionConfigTool::new(CompactionConfig::default());

        assert_eq!(compact_tool.name(), "compact_context");
        assert_eq!(info_tool.name(), "get_context_info");
        assert_eq!(config_tool.name(), "set_compaction_config");
    }

    #[test]
    fn test_tool_descriptions_non_empty() {
        let config = CompactionConfig::default();
        let compactor = ContextCompactor::new(config).unwrap();
        let compact_tool = CompactContextTool::new(compactor);
        let info_tool = GetContextInfoTool;
        let config_tool = SetCompactionConfigTool::new(CompactionConfig::default());

        assert!(!compact_tool.description().is_empty());
        assert!(!info_tool.description().is_empty());
        assert!(!config_tool.description().is_empty());
    }
}
