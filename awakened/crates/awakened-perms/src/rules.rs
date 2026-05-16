use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Action that a permission rule specifies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAction {
    /// Allow the operation.
    Allow,
    /// Deny the operation.
    Deny,
}

impl fmt::Display for PermissionAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PermissionAction::Allow => write!(f, "allow"),
            PermissionAction::Deny => write!(f, "deny"),
        }
    }
}

/// A single permission rule that matches against tool names, paths, and domains.
///
/// Rules support glob patterns for tool names and file paths, and exact or
/// regex patterns for domains.
///
/// # Pattern formats
///
/// - `tool_pattern`: Glob pattern matching tool names, e.g. `Bash`, `Edit`, `Bash(npm *)`
/// - `path_pattern`: Optional glob pattern for file paths, e.g. `/src/**`, `*.rs`
/// - `domain_pattern`: Optional pattern for web domains, e.g. `example.com`, `*.example.com`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRule {
    /// Unique identifier for the rule.
    pub id: String,
    /// Whether this rule allows or denies.
    pub action: PermissionAction,
    /// Glob pattern matching tool names.
    pub tool_pattern: String,
    /// Optional glob pattern for file paths.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_pattern: Option<String>,
    /// Optional pattern for web domains.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_pattern: Option<String>,
}

impl PermissionRule {
    /// Create a new rule with an auto-generated ID.
    pub fn new(
        action: PermissionAction,
        tool_pattern: impl Into<String>,
        path_pattern: Option<String>,
        domain_pattern: Option<String>,
    ) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = format!("rule-{}", COUNTER.fetch_add(1, Ordering::Relaxed));
        Self {
            id,
            action,
            tool_pattern: tool_pattern.into(),
            path_pattern,
            domain_pattern,
        }
    }

    /// Create a new rule with a specific ID.
    pub fn with_id(
        id: impl Into<String>,
        action: PermissionAction,
        tool_pattern: impl Into<String>,
        path_pattern: Option<String>,
        domain_pattern: Option<String>,
    ) -> Self {
        Self {
            id: id.into(),
            action,
            tool_pattern: tool_pattern.into(),
            path_pattern,
            domain_pattern,
        }
    }

    /// Check if this rule matches the given tool name, path, and domain.
    ///
    /// Returns `true` if all specified patterns match:
    /// - `tool_pattern` must match the tool name (glob with optional parenthesized args)
    /// - `path_pattern` must match the path if both are present
    /// - `domain_pattern` must match the domain if both are present
    pub fn matches(
        &self,
        tool_name: &str,
        path: Option<&str>,
        domain: Option<&str>,
    ) -> bool {
        let tool_matches = self.tool_matches(tool_name);
        let path_matches = match (&self.path_pattern, path) {
            (Some(pattern), Some(p)) => self.path_match(pattern, p),
            (Some(_), None) => false,
            (None, _) => true,
        };
        let domain_matches = match (&self.domain_pattern, domain) {
            (Some(pattern), Some(d)) => self.domain_match(pattern, d),
            (Some(_), None) => false,
            (None, _) => true,
        };
        tool_matches && path_matches && domain_matches
    }

    /// Check if the tool name matches the tool pattern.
    ///
    /// Supports glob patterns and parenthesized argument patterns:
    /// - `Bash` matches "Bash"
    /// - `Bash(npm *)` matches "Bash" when called with "npm run build"
    /// - `Edit(/src/**)` matches "Edit" when called on paths under /src/
    fn tool_matches(&self, tool_name: &str) -> bool {
        let pattern = &self.tool_pattern;

        // Check for parenthesized argument pattern
        if let Some(open) = pattern.find('(') {
            if let Some(close) = pattern.rfind(')') {
                let base_name = &pattern[..open];
                let _arg_pattern = &pattern[open + 1..close];

                // Base name must match exactly
                if tool_name != base_name {
                    return false;
                }

                // For now, if the base name matches, we consider it a match.
                // The argument pattern is used for documentation and can be
                // extended for more precise matching in the future.
                return true;
            }
        }

        // Simple glob match on tool name
        self.glob_match(pattern, tool_name)
    }

    /// Check if a path matches the path pattern using glob matching.
    fn path_match(&self, pattern: &str, path: &str) -> bool {
        self.glob_match(pattern, path)
    }

    /// Check if a domain matches the domain pattern.
    ///
    /// Supports wildcard prefixes: `*.example.com` matches `api.example.com`.
    fn domain_match(&self, pattern: &str, domain: &str) -> bool {
        // Exact match
        if pattern == domain {
            return true;
        }

        // Wildcard subdomain match: *.example.com matches sub.example.com
        if pattern.starts_with("*.") {
            let suffix = &pattern[1..]; // ".example.com"
            return domain.ends_with(suffix);
        }

        // Treat as regex if it looks like one
        if pattern.contains('(') || pattern.contains('[') || pattern.contains('+') {
            if let Ok(re) = Regex::new(pattern) {
                return re.is_match(domain);
            }
        }

        false
    }

    /// Perform glob-style matching.
    fn glob_match(&self, pattern: &str, text: &str) -> bool {
        // Use the glob crate for proper glob matching
        if let Ok(glob_pattern) = glob::Pattern::new(pattern) {
            return glob_pattern.matches(text);
        }

        // Fallback: simple wildcard conversion
        let regex_pattern = pattern
            .replace('.', "\\.")
            .replace("**", "__DOUBLE_STAR__")
            .replace('*', "[^/]*")
            .replace("__DOUBLE_STAR__", ".*")
            .replace('?', ".");

        if let Ok(re) = Regex::new(&format!("^{}$", regex_pattern)) {
            return re.is_match(text);
        }

        false
    }

    /// Parse a rule from a string representation.
    ///
    /// Supported formats:
    /// - `allow Bash` - allow the Bash tool
    /// - `deny Edit(/src/**)` - deny Edit on /src/** paths
    /// - `allow WebFetch(domain:example.com)` - allow WebFetch for example.com
    /// - `deny Bash(npm run *)` - deny Bash with npm run commands
    pub fn parse(input: &str) -> anyhow::Result<Self> {
        let input = input.trim();
        let (action, rest) = if let Some(rest) = input.strip_prefix("allow ") {
            (PermissionAction::Allow, rest.trim())
        } else if let Some(rest) = input.strip_prefix("deny ") {
            (PermissionAction::Deny, rest.trim())
        } else {
            anyhow::bail!("rule must start with 'allow' or 'deny'");
        };

        if rest.is_empty() {
            anyhow::bail!("rule must specify a tool pattern");
        }

        let (tool_pattern, path_pattern, domain_pattern) = Self::parse_rest(rest)?;

        Ok(Self::new(action, tool_pattern, path_pattern, domain_pattern))
    }

    fn parse_rest(input: &str) -> anyhow::Result<(String, Option<String>, Option<String>)> {
        // Check for parenthesized content
        if let Some(open) = input.find('(') {
            if let Some(close) = input.rfind(')') {
                let base = &input[..open];
                let inner = &input[open + 1..close];

                // Check for domain: prefix
                if let Some(domain) = inner.strip_prefix("domain:") {
                    return Ok((
                        base.to_string(),
                        None,
                        Some(domain.to_string()),
                    ));
                }

                // Check if it looks like a path pattern (starts with / or contains /)
                if inner.starts_with('/') || inner.contains('/') {
                    return Ok((
                        base.to_string(),
                        Some(inner.to_string()),
                        None,
                    ));
                }

                // Otherwise treat as tool argument pattern
                return Ok((input.to_string(), None, None));
            }
        }

        // No parentheses - simple tool name
        Ok((input.to_string(), None, None))
    }
}

impl fmt::Display for PermissionRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.action, self.tool_pattern)?;
        if let Some(path) = &self.path_pattern {
            write!(f, " (path: {path})")?;
        }
        if let Some(domain) = &self.domain_pattern {
            write!(f, " (domain: {domain})")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rule_simple_tool_match() {
        let rule = PermissionRule::new(
            PermissionAction::Allow,
            "Bash",
            None,
            None,
        );
        assert!(rule.matches("Bash", None, None));
        assert!(!rule.matches("Edit", None, None));
    }

    #[test]
    fn test_rule_with_path_pattern() {
        let rule = PermissionRule::new(
            PermissionAction::Allow,
            "Edit",
            Some("/src/**".to_string()),
            None,
        );
        assert!(rule.matches("Edit", Some("/src/main.rs"), None));
        assert!(rule.matches("Edit", Some("/src/lib/mod.rs"), None));
        assert!(!rule.matches("Edit", Some("/tests/test.rs"), None));
        assert!(!rule.matches("Bash", Some("/src/main.rs"), None));
    }

    #[test]
    fn test_rule_with_domain_pattern() {
        let rule = PermissionRule::new(
            PermissionAction::Allow,
            "WebFetch",
            None,
            Some("example.com".to_string()),
        );
        assert!(rule.matches("WebFetch", None, Some("example.com")));
        assert!(!rule.matches("WebFetch", None, Some("other.com")));
    }

    #[test]
    fn test_rule_with_wildcard_domain() {
        let rule = PermissionRule::new(
            PermissionAction::Allow,
            "WebFetch",
            None,
            Some("*.example.com".to_string()),
        );
        assert!(rule.matches("WebFetch", None, Some("api.example.com")));
        assert!(rule.matches("WebFetch", None, Some("cdn.example.com")));
        assert!(!rule.matches("WebFetch", None, Some("example.com")));
        assert!(!rule.matches("WebFetch", None, Some("other.com")));
    }

    #[test]
    fn test_rule_with_tool_arg_pattern() {
        let rule = PermissionRule::new(
            PermissionAction::Deny,
            "Bash(npm run *)",
            None,
            None,
        );
        assert!(rule.matches("Bash", None, None));
        assert!(!rule.matches("Edit", None, None));
    }

    #[test]
    fn test_rule_glob_path_matching() {
        let rule = PermissionRule::new(
            PermissionAction::Deny,
            "Edit",
            Some("*.rs".to_string()),
            None,
        );
        assert!(rule.matches("Edit", Some("main.rs"), None));
        assert!(rule.matches("Edit", Some("lib.rs"), None));
        assert!(!rule.matches("Edit", Some("main.py"), None));
    }

    #[test]
    fn test_rule_parse_allow() {
        let rule = PermissionRule::parse("allow Bash").unwrap();
        assert_eq!(rule.action, PermissionAction::Allow);
        assert_eq!(rule.tool_pattern, "Bash");
        assert!(rule.path_pattern.is_none());
        assert!(rule.domain_pattern.is_none());
    }

    #[test]
    fn test_rule_parse_deny_with_path() {
        let rule = PermissionRule::parse("deny Edit(/src/**)").unwrap();
        assert_eq!(rule.action, PermissionAction::Deny);
        assert_eq!(rule.tool_pattern, "Edit");
        assert_eq!(rule.path_pattern, Some("/src/**".to_string()));
    }

    #[test]
    fn test_rule_parse_with_domain() {
        let rule = PermissionRule::parse("allow WebFetch(domain:example.com)").unwrap();
        assert_eq!(rule.action, PermissionAction::Allow);
        assert_eq!(rule.tool_pattern, "WebFetch");
        assert_eq!(rule.domain_pattern, Some("example.com".to_string()));
    }

    #[test]
    fn test_rule_parse_deny_npm() {
        let rule = PermissionRule::parse("deny Bash(npm run *)").unwrap();
        assert_eq!(rule.action, PermissionAction::Deny);
        assert_eq!(rule.tool_pattern, "Bash(npm run *)");
    }

    #[test]
    fn test_rule_parse_invalid() {
        assert!(PermissionRule::parse("invalid").is_err());
        assert!(PermissionRule::parse("allow").is_err());
    }

    #[test]
    fn test_rule_display() {
        let rule = PermissionRule::new(
            PermissionAction::Allow,
            "Bash",
            None,
            None,
        );
        assert_eq!(format!("{rule}"), "allow Bash");

        let rule = PermissionRule::new(
            PermissionAction::Deny,
            "Edit",
            Some("/src/**".to_string()),
            None,
        );
        assert_eq!(format!("{rule}"), "deny Edit (path: /src/**)");
    }

    #[test]
    fn test_rule_serialize() {
        let rule = PermissionRule::with_id(
            "test-1",
            PermissionAction::Allow,
            "Bash",
            None,
            Some("example.com".to_string()),
        );
        let json = serde_json::to_string(&rule).unwrap();
        assert!(json.contains("\"allow\""));
        assert!(json.contains("\"Bash\""));
        assert!(json.contains("example.com"));
    }

    #[test]
    fn test_rule_deserialize() {
        let json = r#"{
            "id": "test-2",
            "action": "deny",
            "tool_pattern": "Edit",
            "path_pattern": "/src/**"
        }"#;
        let rule: PermissionRule = serde_json::from_str(json).unwrap();
        assert_eq!(rule.id, "test-2");
        assert_eq!(rule.action, PermissionAction::Deny);
        assert_eq!(rule.tool_pattern, "Edit");
        assert_eq!(rule.path_pattern, Some("/src/**".to_string()));
    }

    #[test]
    fn test_rule_matches_all_conditions() {
        let rule = PermissionRule::new(
            PermissionAction::Allow,
            "WebFetch",
            None,
            Some("api.example.com".to_string()),
        );
        // Must match tool AND domain
        assert!(rule.matches("WebFetch", None, Some("api.example.com")));
        assert!(!rule.matches("Bash", None, Some("api.example.com")));
        assert!(!rule.matches("WebFetch", None, Some("other.com")));
    }

    #[test]
    fn test_action_display() {
        assert_eq!(PermissionAction::Allow.to_string(), "allow");
        assert_eq!(PermissionAction::Deny.to_string(), "deny");
    }
}
