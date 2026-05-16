use serde::{Deserialize, Serialize};
use std::fmt;

/// Permission mode that controls how the system handles tool execution prompts.
///
/// Each mode defines a different level of automation and safety:
/// - `Default`: Asks before edits and shell commands
/// - `AcceptEdits`: Auto-approves edits and common filesystem commands
/// - `Plan`: Read-only mode, no modifications allowed
/// - `Auto`: Background safety checks with automatic decisions
/// - `DontAsk`: Deny unless explicit allow rules match
/// - `Bypass`: No prompts, everything allowed
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PermissionMode {
    /// Asks before edits and shell commands.
    #[default]
    Default,
    /// Auto-approve edits and common filesystem commands.
    AcceptEdits,
    /// Read-only mode, no modifications allowed.
    Plan,
    /// Background safety checks with automatic decisions.
    Auto,
    /// Deny unless explicit allow rules match.
    DontAsk,
    /// No prompts, everything allowed.
    Bypass,
}

impl PermissionMode {
    /// Returns true if this mode allows read-only operations without prompting.
    pub fn allows_read(&self) -> bool {
        matches!(
            self,
            PermissionMode::Default
                | PermissionMode::AcceptEdits
                | PermissionMode::Auto
                | PermissionMode::Bypass
        )
    }

    /// Returns true if this mode allows file edits without prompting.
    pub fn allows_edits(&self) -> bool {
        matches!(
            self,
            PermissionMode::AcceptEdits | PermissionMode::Auto | PermissionMode::Bypass
        )
    }

    /// Returns true if this mode allows shell commands without prompting.
    pub fn allows_shell(&self) -> bool {
        matches!(self, PermissionMode::Auto | PermissionMode::Bypass)
    }

    /// Returns true if this mode allows web requests without prompting.
    pub fn allows_web(&self) -> bool {
        matches!(
            self,
            PermissionMode::Default
                | PermissionMode::AcceptEdits
                | PermissionMode::Auto
                | PermissionMode::Bypass
        )
    }

    /// Returns true if this mode is read-only (Plan mode).
    pub fn is_read_only(&self) -> bool {
        matches!(self, PermissionMode::Plan)
    }

    /// Returns true if this mode bypasses all permission checks.
    pub fn is_bypass(&self) -> bool {
        matches!(self, PermissionMode::Bypass)
    }

    /// Returns true if this mode defaults to deny when no rules match.
    pub fn defaults_to_deny(&self) -> bool {
        matches!(self, PermissionMode::DontAsk | PermissionMode::Plan)
    }
}

impl fmt::Display for PermissionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PermissionMode::Default => write!(f, "default"),
            PermissionMode::AcceptEdits => write!(f, "accept-edits"),
            PermissionMode::Plan => write!(f, "plan"),
            PermissionMode::Auto => write!(f, "auto"),
            PermissionMode::DontAsk => write!(f, "dont-ask"),
            PermissionMode::Bypass => write!(f, "bypass"),
        }
    }
}

impl std::str::FromStr for PermissionMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "default" => Ok(PermissionMode::Default),
            "accept-edits" | "acceptedits" | "accept_edits" => Ok(PermissionMode::AcceptEdits),
            "plan" => Ok(PermissionMode::Plan),
            "auto" => Ok(PermissionMode::Auto),
            "dont-ask" | "dontask" | "dont_ask" => Ok(PermissionMode::DontAsk),
            "bypass" => Ok(PermissionMode::Bypass),
            _ => Err(format!("unknown permission mode: {s}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_mode() {
        let mode = PermissionMode::default();
        assert_eq!(mode, PermissionMode::Default);
    }

    #[test]
    fn test_allows_read() {
        assert!(PermissionMode::Default.allows_read());
        assert!(PermissionMode::AcceptEdits.allows_read());
        assert!(PermissionMode::Auto.allows_read());
        assert!(PermissionMode::Bypass.allows_read());
        assert!(!PermissionMode::Plan.allows_read());
        assert!(!PermissionMode::DontAsk.allows_read());
    }

    #[test]
    fn test_allows_edits() {
        assert!(!PermissionMode::Default.allows_edits());
        assert!(PermissionMode::AcceptEdits.allows_edits());
        assert!(PermissionMode::Auto.allows_edits());
        assert!(PermissionMode::Bypass.allows_edits());
        assert!(!PermissionMode::Plan.allows_edits());
        assert!(!PermissionMode::DontAsk.allows_edits());
    }

    #[test]
    fn test_allows_shell() {
        assert!(!PermissionMode::Default.allows_shell());
        assert!(!PermissionMode::AcceptEdits.allows_shell());
        assert!(PermissionMode::Auto.allows_shell());
        assert!(PermissionMode::Bypass.allows_shell());
        assert!(!PermissionMode::Plan.allows_shell());
        assert!(!PermissionMode::DontAsk.allows_shell());
    }

    #[test]
    fn test_is_read_only() {
        assert!(PermissionMode::Plan.is_read_only());
        assert!(!PermissionMode::Default.is_read_only());
        assert!(!PermissionMode::Bypass.is_read_only());
    }

    #[test]
    fn test_is_bypass() {
        assert!(PermissionMode::Bypass.is_bypass());
        assert!(!PermissionMode::Default.is_bypass());
    }

    #[test]
    fn test_defaults_to_deny() {
        assert!(PermissionMode::DontAsk.defaults_to_deny());
        assert!(PermissionMode::Plan.defaults_to_deny());
        assert!(!PermissionMode::Default.defaults_to_deny());
        assert!(!PermissionMode::Bypass.defaults_to_deny());
    }

    #[test]
    fn test_display() {
        assert_eq!(PermissionMode::Default.to_string(), "default");
        assert_eq!(PermissionMode::AcceptEdits.to_string(), "accept-edits");
        assert_eq!(PermissionMode::Plan.to_string(), "plan");
        assert_eq!(PermissionMode::Auto.to_string(), "auto");
        assert_eq!(PermissionMode::DontAsk.to_string(), "dont-ask");
        assert_eq!(PermissionMode::Bypass.to_string(), "bypass");
    }

    #[test]
    fn test_from_str() {
        assert_eq!(
            "default".parse::<PermissionMode>().unwrap(),
            PermissionMode::Default
        );
        assert_eq!(
            "accept-edits".parse::<PermissionMode>().unwrap(),
            PermissionMode::AcceptEdits
        );
        assert_eq!(
            "plan".parse::<PermissionMode>().unwrap(),
            PermissionMode::Plan
        );
        assert_eq!(
            "auto".parse::<PermissionMode>().unwrap(),
            PermissionMode::Auto
        );
        assert_eq!(
            "dont-ask".parse::<PermissionMode>().unwrap(),
            PermissionMode::DontAsk
        );
        assert_eq!(
            "bypass".parse::<PermissionMode>().unwrap(),
            PermissionMode::Bypass
        );
        assert!("unknown".parse::<PermissionMode>().is_err());
    }

    #[test]
    fn test_from_str_case_insensitive() {
        assert_eq!(
            "DEFAULT".parse::<PermissionMode>().unwrap(),
            PermissionMode::Default
        );
        assert_eq!(
            "BYPASS".parse::<PermissionMode>().unwrap(),
            PermissionMode::Bypass
        );
    }

    #[test]
    fn test_serialize_deserialize() {
        let mode = PermissionMode::AcceptEdits;
        let json = serde_json::to_string(&mode).unwrap();
        assert_eq!(json, "\"accept_edits\"");
        let deserialized: PermissionMode = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, mode);
    }
}
