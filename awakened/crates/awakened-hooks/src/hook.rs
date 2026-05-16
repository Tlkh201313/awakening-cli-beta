use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::event::HookEvent;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum HookType {
    Command,
    Http,
    Prompt,
}

impl std::fmt::Display for HookType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HookType::Command => write!(f, "command"),
            HookType::Http => write!(f, "http"),
            HookType::Prompt => write!(f, "prompt"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookDefinition {
    pub id: String,
    pub event: String,
    pub hook_type: HookType,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub url: String,
    pub pattern: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
}

fn default_enabled() -> bool {
    true
}

fn default_timeout() -> u64 {
    30
}

impl HookDefinition {
    pub fn matches_event(&self, event: &HookEvent) -> bool {
        if !self.enabled {
            return false;
        }

        if self.event != event.name() {
            return false;
        }

        if let Some(ref pattern_str) = self.pattern {
            if let Some(tool_name) = event.tool_name() {
                if let Ok(re) = Regex::new(pattern_str) {
                    return re.is_match(tool_name);
                }
            }
            return false;
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pre_tool_event(name: &str) -> HookEvent {
        HookEvent::PreToolUse {
            tool_name: name.to_string(),
            args: serde_json::json!({}),
        }
    }

    #[test]
    fn test_matches_event_same_name_no_pattern() {
        let hook = HookDefinition {
            id: "h1".to_string(),
            event: "pre_tool_use".to_string(),
            hook_type: HookType::Command,
            command: "echo hi".to_string(),
            url: String::new(),
            pattern: None,
            enabled: true,
            timeout_secs: 30,
        };
        let event = make_pre_tool_event("Bash");
        assert!(hook.matches_event(&event));
    }

    #[test]
    fn test_matches_event_different_name() {
        let hook = HookDefinition {
            id: "h1".to_string(),
            event: "post_tool_use".to_string(),
            hook_type: HookType::Command,
            command: "echo hi".to_string(),
            url: String::new(),
            pattern: None,
            enabled: true,
            timeout_secs: 30,
        };
        let event = make_pre_tool_event("Bash");
        assert!(!hook.matches_event(&event));
    }

    #[test]
    fn test_matches_event_disabled() {
        let hook = HookDefinition {
            id: "h1".to_string(),
            event: "pre_tool_use".to_string(),
            hook_type: HookType::Command,
            command: "echo hi".to_string(),
            url: String::new(),
            pattern: None,
            enabled: false,
            timeout_secs: 30,
        };
        let event = make_pre_tool_event("Bash");
        assert!(!hook.matches_event(&event));
    }

    #[test]
    fn test_matches_event_pattern_match() {
        let hook = HookDefinition {
            id: "h1".to_string(),
            event: "pre_tool_use".to_string(),
            hook_type: HookType::Command,
            command: "echo hi".to_string(),
            url: String::new(),
            pattern: Some(r"^Ba".to_string()),
            enabled: true,
            timeout_secs: 30,
        };
        let event = make_pre_tool_event("Bash");
        assert!(hook.matches_event(&event));
    }

    #[test]
    fn test_matches_event_pattern_no_match() {
        let hook = HookDefinition {
            id: "h1".to_string(),
            event: "pre_tool_use".to_string(),
            hook_type: HookType::Command,
            command: "echo hi".to_string(),
            url: String::new(),
            pattern: Some(r"^Re".to_string()),
            enabled: true,
            timeout_secs: 30,
        };
        let event = make_pre_tool_event("Bash");
        assert!(!hook.matches_event(&event));
    }

    #[test]
    fn test_matches_event_pattern_on_non_tool_event() {
        let hook = HookDefinition {
            id: "h1".to_string(),
            event: "session_start".to_string(),
            hook_type: HookType::Command,
            command: "echo hi".to_string(),
            url: String::new(),
            pattern: Some(r".*".to_string()),
            enabled: true,
            timeout_secs: 30,
        };
        let event = HookEvent::SessionStart {
            session_id: "x".to_string(),
        };
        // pattern requires tool_name, session_start has none -> no match
        assert!(!hook.matches_event(&event));
    }

    #[test]
    fn test_hook_type_display() {
        assert_eq!(HookType::Command.to_string(), "command");
        assert_eq!(HookType::Http.to_string(), "http");
        assert_eq!(HookType::Prompt.to_string(), "prompt");
    }

    #[test]
    fn test_default_values() {
        let json = r#"{
            "id": "h1",
            "event": "pre_tool_use",
            "hook_type": "command",
            "command": "echo hi"
        }"#;
        let hook: HookDefinition = serde_json::from_str(json).unwrap();
        assert!(hook.enabled);
        assert_eq!(hook.timeout_secs, 30);
    }
}
