use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HookEvent {
    PreToolUse {
        tool_name: String,
        args: serde_json::Value,
    },
    PostToolUse {
        tool_name: String,
        result: serde_json::Value,
    },
    SessionStart {
        session_id: String,
    },
    SessionEnd {
        session_id: String,
    },
    PromptSubmit {
        prompt: String,
    },
    PermissionRequest {
        tool_name: String,
        action: String,
    },
    Compaction {
        messages_before: usize,
        messages_after: usize,
    },
}

impl HookEvent {
    pub fn name(&self) -> &str {
        match self {
            HookEvent::PreToolUse { .. } => "pre_tool_use",
            HookEvent::PostToolUse { .. } => "post_tool_use",
            HookEvent::SessionStart { .. } => "session_start",
            HookEvent::SessionEnd { .. } => "session_end",
            HookEvent::PromptSubmit { .. } => "prompt_submit",
            HookEvent::PermissionRequest { .. } => "permission_request",
            HookEvent::Compaction { .. } => "compaction",
        }
    }

    pub fn tool_name(&self) -> Option<&str> {
        match self {
            HookEvent::PreToolUse { tool_name, .. } => Some(tool_name),
            HookEvent::PostToolUse { tool_name, .. } => Some(tool_name),
            HookEvent::PermissionRequest { tool_name, .. } => Some(tool_name),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_name_pre_tool_use() {
        let event = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({"command": "ls"}),
        };
        assert_eq!(event.name(), "pre_tool_use");
    }

    #[test]
    fn test_event_name_post_tool_use() {
        let event = HookEvent::PostToolUse {
            tool_name: "Read".to_string(),
            result: serde_json::json!({"content": "hello"}),
        };
        assert_eq!(event.name(), "post_tool_use");
    }

    #[test]
    fn test_event_name_session_start() {
        let event = HookEvent::SessionStart {
            session_id: "abc-123".to_string(),
        };
        assert_eq!(event.name(), "session_start");
    }

    #[test]
    fn test_event_name_session_end() {
        let event = HookEvent::SessionEnd {
            session_id: "abc-123".to_string(),
        };
        assert_eq!(event.name(), "session_end");
    }

    #[test]
    fn test_event_name_prompt_submit() {
        let event = HookEvent::PromptSubmit {
            prompt: "hello".to_string(),
        };
        assert_eq!(event.name(), "prompt_submit");
    }

    #[test]
    fn test_event_name_permission_request() {
        let event = HookEvent::PermissionRequest {
            tool_name: "Bash".to_string(),
            action: "execute".to_string(),
        };
        assert_eq!(event.name(), "permission_request");
    }

    #[test]
    fn test_event_name_compaction() {
        let event = HookEvent::Compaction {
            messages_before: 100,
            messages_after: 20,
        };
        assert_eq!(event.name(), "compaction");
    }

    #[test]
    fn test_tool_name_returns_some_for_tool_events() {
        let pre = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({}),
        };
        assert_eq!(pre.tool_name(), Some("Bash"));

        let post = HookEvent::PostToolUse {
            tool_name: "Read".to_string(),
            result: serde_json::json!({}),
        };
        assert_eq!(post.tool_name(), Some("Read"));

        let perm = HookEvent::PermissionRequest {
            tool_name: "Write".to_string(),
            action: "write".to_string(),
        };
        assert_eq!(perm.tool_name(), Some("Write"));
    }

    #[test]
    fn test_tool_name_returns_none_for_non_tool_events() {
        let session = HookEvent::SessionStart {
            session_id: "x".to_string(),
        };
        assert!(session.tool_name().is_none());

        let prompt = HookEvent::PromptSubmit {
            prompt: "hi".to_string(),
        };
        assert!(prompt.tool_name().is_none());

        let compaction = HookEvent::Compaction {
            messages_before: 10,
            messages_after: 5,
        };
        assert!(compaction.tool_name().is_none());
    }

    #[test]
    fn test_event_serialization() {
        let event = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({"command": "ls"}),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("pre_tool_use"));
        assert!(json.contains("Bash"));
    }

    #[test]
    fn test_event_deserialization() {
        let json = r#"{"type":"session_start","session_id":"s1"}"#;
        let event: HookEvent = serde_json::from_str(json).unwrap();
        assert!(matches!(event, HookEvent::SessionStart { .. }));
    }
}
