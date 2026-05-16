use crate::mode::PermissionMode;
use crate::rules::PermissionRule;
use serde::{Deserialize, Serialize};

/// Result of a permission check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionResult {
    /// Operation is allowed without prompting.
    Allow,
    /// Operation is denied.
    Deny,
    /// Operation requires user confirmation.
    Ask,
}

impl PermissionResult {
    /// Returns true if the operation can proceed without prompting.
    pub fn is_allowed(&self) -> bool {
        matches!(self, PermissionResult::Allow)
    }

    /// Returns true if the operation is explicitly denied.
    pub fn is_denied(&self) -> bool {
        matches!(self, PermissionResult::Deny)
    }

    /// Returns true if user confirmation is required.
    pub fn requires_ask(&self) -> bool {
        matches!(self, PermissionResult::Ask)
    }
}

/// Checks permissions against allow/deny rules and the current mode.
///
/// Deny rules always take priority over allow rules.
/// When no rules match, the mode determines the default behavior.
#[derive(Debug, Clone, Default)]
pub struct PermissionChecker {
    allow_rules: Vec<PermissionRule>,
    deny_rules: Vec<PermissionRule>,
}

impl PermissionChecker {
    /// Create a new empty permission checker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a permission checker with the given rules.
    pub fn with_rules(allow_rules: Vec<PermissionRule>, deny_rules: Vec<PermissionRule>) -> Self {
        Self {
            allow_rules,
            deny_rules,
        }
    }

    /// Add an allow rule.
    pub fn add_allow_rule(&mut self, rule: PermissionRule) {
        self.allow_rules.push(rule);
    }

    /// Add a deny rule.
    pub fn add_deny_rule(&mut self, rule: PermissionRule) {
        self.deny_rules.push(rule);
    }

    /// Set the allow rules.
    pub fn set_allow_rules(&mut self, rules: Vec<PermissionRule>) {
        self.allow_rules = rules;
    }

    /// Set the deny rules.
    pub fn set_deny_rules(&mut self, rules: Vec<PermissionRule>) {
        self.deny_rules = rules;
    }

    /// Get the allow rules.
    pub fn allow_rules(&self) -> &[PermissionRule] {
        &self.allow_rules
    }

    /// Get the deny rules.
    pub fn deny_rules(&self) -> &[PermissionRule] {
        &self.deny_rules
    }

    /// Check if an operation is allowed, denied, or requires asking.
    ///
    /// # Priority
    /// 1. If any deny rule matches, return `Deny`
    /// 2. If any allow rule matches, return `Allow`
    /// 3. Fall back to mode-based default
    pub fn check(
        &self,
        tool_name: &str,
        path: Option<&str>,
        domain: Option<&str>,
        mode: PermissionMode,
    ) -> PermissionResult {
        // Bypass mode allows everything
        if mode.is_bypass() {
            return PermissionResult::Allow;
        }

        // Check deny rules first (deny takes priority)
        for rule in &self.deny_rules {
            if rule.matches(tool_name, path, domain) {
                return PermissionResult::Deny;
            }
        }

        // Check allow rules
        for rule in &self.allow_rules {
            if rule.matches(tool_name, path, domain) {
                return PermissionResult::Allow;
            }
        }

        // No rules matched - use mode default
        self.mode_default(tool_name, mode)
    }

    /// Determine the default result based on mode and tool type.
    fn mode_default(&self, tool_name: &str, mode: PermissionMode) -> PermissionResult {
        match mode {
            PermissionMode::Bypass => PermissionResult::Allow,
            PermissionMode::Plan => PermissionResult::Deny,
            PermissionMode::DontAsk => PermissionResult::Deny,
            PermissionMode::Default => {
                // Ask for potentially destructive operations
                if Self::is_write_tool(tool_name) || Self::is_shell_tool(tool_name) {
                    PermissionResult::Ask
                } else {
                    PermissionResult::Allow
                }
            }
            PermissionMode::AcceptEdits => {
                if Self::is_shell_tool(tool_name) {
                    PermissionResult::Ask
                } else {
                    PermissionResult::Allow
                }
            }
            PermissionMode::Auto => {
                // Auto mode allows most operations but asks for dangerous ones
                if Self::is_dangerous_tool(tool_name) {
                    PermissionResult::Ask
                } else {
                    PermissionResult::Allow
                }
            }
        }
    }

    /// Check if the tool is a write/modification tool.
    fn is_write_tool(tool_name: &str) -> bool {
        matches!(
            tool_name,
            "Edit" | "Write" | "MultiEdit" | "Replace" | "CreateFile" | "DeleteFile"
        )
    }

    /// Check if the tool is a shell command tool.
    fn is_shell_tool(tool_name: &str) -> bool {
        matches!(tool_name, "Bash" | "Shell" | "Exec")
    }

    /// Check if the tool is considered dangerous (destructive or network-wide).
    fn is_dangerous_tool(tool_name: &str) -> bool {
        matches!(
            tool_name,
            "Bash"
                | "Shell"
                | "DeleteFile"
                | "Write"
                | "MultiEdit"
                | "WebFetch"
                | "Browser"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::PermissionAction;

    fn make_rule(action: PermissionAction, tool: &str, path: Option<&str>) -> PermissionRule {
        PermissionRule::new(action, tool, path.map(String::from), None)
    }

    #[test]
    fn test_deny_takes_priority() {
        let mut checker = PermissionChecker::new();
        checker.add_allow_rule(make_rule(PermissionAction::Allow, "Bash", None));
        checker.add_deny_rule(make_rule(
            PermissionAction::Deny,
            "Bash",
            Some("/dangerous/**"),
        ));

        // Allow rule matches but deny rule with path doesn't
        assert_eq!(
            checker.check("Bash", Some("/safe/file.sh"), None, PermissionMode::Default),
            PermissionResult::Allow
        );

        // Deny rule matches
        assert_eq!(
            checker.check("Bash", Some("/dangerous/script.sh"), None, PermissionMode::Default),
            PermissionResult::Deny
        );
    }

    #[test]
    fn test_allow_rule_match() {
        let mut checker = PermissionChecker::new();
        checker.add_allow_rule(make_rule(PermissionAction::Allow, "Edit", None));

        assert_eq!(
            checker.check("Edit", None, None, PermissionMode::Default),
            PermissionResult::Allow
        );
        assert_eq!(
            checker.check("Bash", None, None, PermissionMode::Default),
            PermissionResult::Ask
        );
    }

    #[test]
    fn test_no_rules_default_mode() {
        let checker = PermissionChecker::new();

        // Default mode asks for write tools
        assert_eq!(
            checker.check("Edit", None, None, PermissionMode::Default),
            PermissionResult::Ask
        );
        assert_eq!(
            checker.check("Bash", None, None, PermissionMode::Default),
            PermissionResult::Ask
        );
        // Read tools are allowed
        assert_eq!(
            checker.check("Read", None, None, PermissionMode::Default),
            PermissionResult::Allow
        );
    }

    #[test]
    fn test_no_rules_accept_edits_mode() {
        let checker = PermissionChecker::new();

        assert_eq!(
            checker.check("Edit", None, None, PermissionMode::AcceptEdits),
            PermissionResult::Allow
        );
        assert_eq!(
            checker.check("Bash", None, None, PermissionMode::AcceptEdits),
            PermissionResult::Ask
        );
    }

    #[test]
    fn test_no_rules_plan_mode() {
        let checker = PermissionChecker::new();

        assert_eq!(
            checker.check("Edit", None, None, PermissionMode::Plan),
            PermissionResult::Deny
        );
        assert_eq!(
            checker.check("Read", None, None, PermissionMode::Plan),
            PermissionResult::Deny
        );
    }

    #[test]
    fn test_no_rules_auto_mode() {
        let checker = PermissionChecker::new();

        assert_eq!(
            checker.check("Read", None, None, PermissionMode::Auto),
            PermissionResult::Allow
        );
        assert_eq!(
            checker.check("Bash", None, None, PermissionMode::Auto),
            PermissionResult::Ask
        );
        assert_eq!(
            checker.check("Edit", None, None, PermissionMode::Auto),
            PermissionResult::Allow
        );
    }

    #[test]
    fn test_no_rules_dont_ask_mode() {
        let checker = PermissionChecker::new();

        assert_eq!(
            checker.check("Edit", None, None, PermissionMode::DontAsk),
            PermissionResult::Deny
        );
        assert_eq!(
            checker.check("Read", None, None, PermissionMode::DontAsk),
            PermissionResult::Deny
        );
    }

    #[test]
    fn test_bypass_mode_allows_everything() {
        let mut checker = PermissionChecker::new();
        checker.add_deny_rule(make_rule(PermissionAction::Deny, "Bash", None));

        // Even with deny rules, bypass allows everything
        assert_eq!(
            checker.check("Bash", None, None, PermissionMode::Bypass),
            PermissionResult::Allow
        );
    }

    #[test]
    fn test_with_rules_constructor() {
        let allow = vec![make_rule(PermissionAction::Allow, "Edit", None)];
        let deny = vec![make_rule(
            PermissionAction::Deny,
            "Bash",
            Some("rm -rf *"),
        )];
        let checker = PermissionChecker::with_rules(allow, deny);

        assert_eq!(checker.allow_rules().len(), 1);
        assert_eq!(checker.deny_rules().len(), 1);
    }

    #[test]
    fn test_set_rules() {
        let mut checker = PermissionChecker::new();
        checker.set_allow_rules(vec![make_rule(PermissionAction::Allow, "Read", None)]);
        checker.set_deny_rules(vec![make_rule(PermissionAction::Deny, "Bash", None)]);

        assert_eq!(checker.allow_rules().len(), 1);
        assert_eq!(checker.deny_rules().len(), 1);
    }

    #[test]
    fn test_permission_result_helpers() {
        assert!(PermissionResult::Allow.is_allowed());
        assert!(!PermissionResult::Allow.is_denied());
        assert!(!PermissionResult::Allow.requires_ask());

        assert!(!PermissionResult::Deny.is_allowed());
        assert!(PermissionResult::Deny.is_denied());
        assert!(!PermissionResult::Deny.requires_ask());

        assert!(!PermissionResult::Ask.is_allowed());
        assert!(!PermissionResult::Ask.is_denied());
        assert!(PermissionResult::Ask.requires_ask());
    }

    #[test]
    fn test_permission_result_serialize() {
        let result = PermissionResult::Ask;
        let json = serde_json::to_string(&result).unwrap();
        assert_eq!(json, "\"ask\"");
        let deserialized: PermissionResult = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, result);
    }
}
