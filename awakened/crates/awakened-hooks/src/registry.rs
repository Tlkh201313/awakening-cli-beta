use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::event::HookEvent;
use crate::hook::HookDefinition;

#[derive(Debug, Serialize, Deserialize)]
struct HookConfig {
    hooks: Vec<HookDefinition>,
}

#[derive(Debug, Default)]
pub struct HookRegistry {
    hooks: HashMap<String, HookDefinition>,
}

impl HookRegistry {
    pub fn new() -> Self {
        Self {
            hooks: HashMap::new(),
        }
    }

    pub fn register(&mut self, hook: HookDefinition) {
        self.hooks.insert(hook.id.clone(), hook);
    }

    pub fn unregister(&mut self, id: &str) -> Option<HookDefinition> {
        self.hooks.remove(id)
    }

    pub fn get_for_event(&self, event: &HookEvent) -> Vec<&HookDefinition> {
        self.hooks
            .values()
            .filter(|h| h.matches_event(event))
            .collect()
    }

    pub fn list(&self) -> Vec<&HookDefinition> {
        self.hooks.values().collect()
    }

    pub fn load_from_config(&mut self, path: &Path) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        let config: HookConfig = serde_json::from_str(&content)?;
        for hook in config.hooks {
            self.hooks.insert(hook.id.clone(), hook);
        }
        Ok(())
    }

    pub fn save_to_config(&self, path: &Path) -> Result<()> {
        let config = HookConfig {
            hooks: self.hooks.values().cloned().collect(),
        };
        let content = serde_json::to_string_pretty(&config)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::HookType;

    fn make_hook(id: &str, event: &str) -> HookDefinition {
        HookDefinition {
            id: id.to_string(),
            event: event.to_string(),
            hook_type: HookType::Command,
            command: "echo test".to_string(),
            url: String::new(),
            pattern: None,
            enabled: true,
            timeout_secs: 30,
        }
    }

    #[test]
    fn test_register_and_list() {
        let mut registry = HookRegistry::new();
        registry.register(make_hook("h1", "pre_tool_use"));
        registry.register(make_hook("h2", "session_start"));
        assert_eq!(registry.list().len(), 2);
    }

    #[test]
    fn test_unregister() {
        let mut registry = HookRegistry::new();
        registry.register(make_hook("h1", "pre_tool_use"));
        let removed = registry.unregister("h1");
        assert!(removed.is_some());
        assert_eq!(registry.list().len(), 0);
    }

    #[test]
    fn test_unregister_nonexistent() {
        let mut registry = HookRegistry::new();
        let removed = registry.unregister("nope");
        assert!(removed.is_none());
    }

    #[test]
    fn test_get_for_event() {
        let mut registry = HookRegistry::new();
        registry.register(make_hook("h1", "pre_tool_use"));
        registry.register(make_hook("h2", "pre_tool_use"));
        registry.register(make_hook("h3", "session_start"));

        let event = HookEvent::PreToolUse {
            tool_name: "Bash".to_string(),
            args: serde_json::json!({}),
        };
        let matching = registry.get_for_event(&event);
        assert_eq!(matching.len(), 2);
    }

    #[test]
    fn test_get_for_event_no_match() {
        let mut registry = HookRegistry::new();
        registry.register(make_hook("h1", "pre_tool_use"));

        let event = HookEvent::SessionStart {
            session_id: "x".to_string(),
        };
        let matching = registry.get_for_event(&event);
        assert!(matching.is_empty());
    }

    #[test]
    fn test_save_and_load_config() {
        let dir = std::env::temp_dir();
        let path = dir.join("test_hooks_config.json");

        let mut registry = HookRegistry::new();
        registry.register(make_hook("h1", "pre_tool_use"));
        registry.register(make_hook("h2", "session_start"));

        registry.save_to_config(&path).unwrap();
        assert!(path.exists());

        let mut registry2 = HookRegistry::new();
        registry2.load_from_config(&path).unwrap();
        assert_eq!(registry2.list().len(), 2);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_load_from_nonexistent_file() {
        let mut registry = HookRegistry::new();
        let result = registry.load_from_config(Path::new("/no/such/file.json"));
        assert!(result.is_err());
    }

    #[test]
    fn test_load_from_invalid_json() {
        let dir = std::env::temp_dir();
        let path = dir.join("test_hooks_invalid.json");
        std::fs::write(&path, "not json").unwrap();

        let mut registry = HookRegistry::new();
        let result = registry.load_from_config(&path);
        assert!(result.is_err());

        let _ = std::fs::remove_file(&path);
    }
}
