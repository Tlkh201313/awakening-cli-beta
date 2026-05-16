use crate::checker::PermissionChecker;
use crate::mode::PermissionMode;
use crate::rules::PermissionRule;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// A complete permission policy that can be loaded and saved.
///
/// Contains the permission mode, allow/deny rules, and a set of trusted tools
/// that are always allowed regardless of other rules.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionPolicy {
    /// The current permission mode.
    pub mode: PermissionMode,
    /// Rules that allow operations.
    #[serde(default)]
    pub allow_rules: Vec<PermissionRule>,
    /// Rules that deny operations.
    #[serde(default)]
    pub deny_rules: Vec<PermissionRule>,
    /// Tool names that are always allowed without checking rules.
    #[serde(default)]
    pub trusted_tools: HashSet<String>,
}

impl PermissionPolicy {
    /// Create a new policy with the given mode.
    pub fn new(mode: PermissionMode) -> Self {
        Self {
            mode,
            allow_rules: Vec::new(),
            deny_rules: Vec::new(),
            trusted_tools: HashSet::new(),
        }
    }

    /// Create a policy with default mode.
    pub fn default_policy() -> Self {
        Self::new(PermissionMode::Default)
    }

    /// Add an allow rule.
    pub fn add_allow_rule(&mut self, rule: PermissionRule) {
        self.allow_rules.push(rule);
    }

    /// Add a deny rule.
    pub fn add_deny_rule(&mut self, rule: PermissionRule) {
        self.deny_rules.push(rule);
    }

    /// Remove a rule by ID from either allow or deny rules.
    /// Returns true if a rule was found and removed.
    pub fn remove_rule(&mut self, id: &str) -> bool {
        let before = self.allow_rules.len() + self.deny_rules.len();
        self.allow_rules.retain(|r| r.id != id);
        self.deny_rules.retain(|r| r.id != id);
        let after = self.allow_rules.len() + self.deny_rules.len();
        before != after
    }

    /// Add a trusted tool.
    pub fn add_trusted_tool(&mut self, tool_name: impl Into<String>) {
        self.trusted_tools.insert(tool_name.into());
    }

    /// Remove a trusted tool.
    pub fn remove_trusted_tool(&mut self, tool_name: &str) -> bool {
        self.trusted_tools.remove(tool_name)
    }

    /// Check if a tool is trusted.
    pub fn is_trusted_tool(&self, tool_name: &str) -> bool {
        self.trusted_tools.contains(tool_name)
    }

    /// Build a `PermissionChecker` from this policy.
    pub fn checker(&self) -> PermissionChecker {
        PermissionChecker::with_rules(
            self.allow_rules.clone(),
            self.deny_rules.clone(),
        )
    }

    /// Serialize the policy to a JSON string.
    pub fn serialize(&self) -> anyhow::Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| anyhow::anyhow!("failed to serialize policy: {e}"))
    }

    /// Deserialize a policy from a JSON string.
    pub fn deserialize(json: &str) -> anyhow::Result<Self> {
        serde_json::from_str(json).map_err(|e| anyhow::anyhow!("failed to deserialize policy: {e}"))
    }

    /// Save the policy to a JSON file.
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                anyhow::anyhow!("failed to create directory {}: {e}", parent.display())
            })?;
        }
        let json = self.serialize()?;
        fs::write(path, json).map_err(|e| {
            anyhow::anyhow!("failed to write policy to {}: {e}", path.display())
        })?;
        Ok(())
    }

    /// Load a policy from a JSON file.
    pub fn load_from_file(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let content = fs::read_to_string(path).map_err(|e| {
            anyhow::anyhow!("failed to read policy from {}: {e}", path.display())
        })?;
        Self::deserialize(&content)
    }

    /// Load a policy from a file, or return a default policy if the file doesn't exist.
    pub fn load_or_default(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        if path.exists() {
            Self::load_from_file(path)
        } else {
            Ok(Self::default_policy())
        }
    }

    /// Get the path where the policy would be stored.
    pub fn default_path() -> PathBuf {
        let mut path = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("awakened");
        path.push("permissions.json");
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::PermissionAction;

    fn make_rule(id: &str, action: PermissionAction, tool: &str) -> PermissionRule {
        PermissionRule::with_id(id, action, tool, None, None)
    }

    #[test]
    fn test_new_policy() {
        let policy = PermissionPolicy::new(PermissionMode::AcceptEdits);
        assert_eq!(policy.mode, PermissionMode::AcceptEdits);
        assert!(policy.allow_rules.is_empty());
        assert!(policy.deny_rules.is_empty());
        assert!(policy.trusted_tools.is_empty());
    }

    #[test]
    fn test_default_policy() {
        let policy = PermissionPolicy::default_policy();
        assert_eq!(policy.mode, PermissionMode::Default);
    }

    #[test]
    fn test_add_allow_rule() {
        let mut policy = PermissionPolicy::default_policy();
        policy.add_allow_rule(make_rule("r1", PermissionAction::Allow, "Bash"));
        assert_eq!(policy.allow_rules.len(), 1);
        assert_eq!(policy.allow_rules[0].id, "r1");
    }

    #[test]
    fn test_add_deny_rule() {
        let mut policy = PermissionPolicy::default_policy();
        policy.add_deny_rule(make_rule("r2", PermissionAction::Deny, "Bash"));
        assert_eq!(policy.deny_rules.len(), 1);
    }

    #[test]
    fn test_remove_rule_from_allow() {
        let mut policy = PermissionPolicy::default_policy();
        policy.add_allow_rule(make_rule("r1", PermissionAction::Allow, "Bash"));
        policy.add_allow_rule(make_rule("r2", PermissionAction::Allow, "Edit"));

        assert!(policy.remove_rule("r1"));
        assert_eq!(policy.allow_rules.len(), 1);
        assert_eq!(policy.allow_rules[0].id, "r2");
    }

    #[test]
    fn test_remove_rule_from_deny() {
        let mut policy = PermissionPolicy::default_policy();
        policy.add_deny_rule(make_rule("r3", PermissionAction::Deny, "Bash"));

        assert!(policy.remove_rule("r3"));
        assert!(policy.deny_rules.is_empty());
    }

    #[test]
    fn test_remove_nonexistent_rule() {
        let mut policy = PermissionPolicy::default_policy();
        assert!(!policy.remove_rule("nonexistent"));
    }

    #[test]
    fn test_trusted_tools() {
        let mut policy = PermissionPolicy::default_policy();
        policy.add_trusted_tool("Read");
        policy.add_trusted_tool("Grep");

        assert!(policy.is_trusted_tool("Read"));
        assert!(policy.is_trusted_tool("Grep"));
        assert!(!policy.is_trusted_tool("Bash"));

        assert!(policy.remove_trusted_tool("Read"));
        assert!(!policy.is_trusted_tool("Read"));
        assert!(!policy.remove_trusted_tool("Read"));
    }

    #[test]
    fn test_serialize_deserialize() {
        let mut policy = PermissionPolicy::new(PermissionMode::Auto);
        policy.add_allow_rule(make_rule("a1", PermissionAction::Allow, "Read"));
        policy.add_deny_rule(make_rule("d1", PermissionAction::Deny, "Bash"));
        policy.add_trusted_tool("Grep");

        let json = policy.serialize().unwrap();
        assert!(json.contains("auto"));
        assert!(json.contains("a1"));
        assert!(json.contains("d1"));
        assert!(json.contains("Grep"));

        let restored = PermissionPolicy::deserialize(&json).unwrap();
        assert_eq!(restored.mode, policy.mode);
        assert_eq!(restored.allow_rules.len(), policy.allow_rules.len());
        assert_eq!(restored.deny_rules.len(), policy.deny_rules.len());
        assert_eq!(restored.trusted_tools, policy.trusted_tools);
    }

    #[test]
    fn test_save_and_load_file() {
        let temp_dir = std::env::temp_dir();
        let path = temp_dir.join("test-perms-policy.json");

        let mut policy = PermissionPolicy::new(PermissionMode::Plan);
        policy.add_trusted_tool("Read");
        policy.save_to_file(&path).unwrap();

        let loaded = PermissionPolicy::load_from_file(&path).unwrap();
        assert_eq!(loaded.mode, PermissionMode::Plan);
        assert!(loaded.is_trusted_tool("Read"));

        // Cleanup
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_load_or_default_existing_file() {
        let temp_dir = std::env::temp_dir();
        let path = temp_dir.join("test-perms-load-or-default.json");

        let policy = PermissionPolicy::new(PermissionMode::Bypass);
        policy.save_to_file(&path).unwrap();

        let loaded = PermissionPolicy::load_or_default(&path).unwrap();
        assert_eq!(loaded.mode, PermissionMode::Bypass);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_load_or_default_missing_file() {
        let temp_dir = std::env::temp_dir();
        let path = temp_dir.join("nonexistent-policy-file.json");

        // Ensure file doesn't exist
        let _ = fs::remove_file(&path);

        let loaded = PermissionPolicy::load_or_default(&path).unwrap();
        assert_eq!(loaded.mode, PermissionMode::Default);
    }

    #[test]
    fn test_checker_from_policy() {
        let mut policy = PermissionPolicy::default_policy();
        policy.add_allow_rule(make_rule("a1", PermissionAction::Allow, "Read"));
        policy.add_deny_rule(make_rule("d1", PermissionAction::Deny, "Bash"));

        let checker = policy.checker();
        assert_eq!(checker.allow_rules().len(), 1);
        assert_eq!(checker.deny_rules().len(), 1);
    }

    #[test]
    fn test_invalid_json_deserialize() {
        let result = PermissionPolicy::deserialize("not json");
        assert!(result.is_err());
    }

    #[test]
    fn test_load_invalid_file() {
        let temp_dir = std::env::temp_dir();
        let path = temp_dir.join("test-invalid-policy.json");
        fs::write(&path, "not json").unwrap();

        let result = PermissionPolicy::load_from_file(&path);
        assert!(result.is_err());

        let _ = fs::remove_file(&path);
    }
}
