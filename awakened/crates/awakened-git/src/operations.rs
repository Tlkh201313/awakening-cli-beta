use std::collections::HashMap;

use anyhow::Result;
use regex::Regex;
use serde_json::Value;

use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};

use crate::error::GitError;

const DANGEROUS_GIT_PATTERNS: &[&str] = &[
    r"push\s+--force",
    r"push\s+-f\b",
    r"push\s+--force-with-lease",
    r"reset\s+--hard",
    r"clean\s+-fd",
    r"clean\s+-f\s+-d",
];

fn is_dangerous(command: &str, args: &[String]) -> Option<String> {
    let full = format!("git {} {}", command, args.join(" "));
    for pattern in DANGEROUS_GIT_PATTERNS {
        if let Ok(re) = Regex::new(pattern) {
            if re.is_match(&full) {
                return Some(full);
            }
        }
    }
    None
}

fn is_dangerous_with_confirm(command: &str, args: &[String]) -> bool {
    if is_dangerous(command, args).is_none() {
        return false;
    }
    args.iter()
        .any(|a| a == "--confirm" || a == "--yes" || a == "-y")
}

async fn run_git(
    command: &str,
    args: &[String],
    working_dir: Option<&str>,
) -> Result<(String, String, i32)> {
    let mut cmd = tokio::process::Command::new("git");
    cmd.arg(command).args(args);

    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }

    let output = cmd.output().await?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let exit_code = output.status.code().unwrap_or(-1);

    Ok((stdout, stderr, exit_code))
}

pub struct GitOperationsTool;

impl Default for GitOperationsTool {
    fn default() -> Self {
        Self::new()
    }
}

impl GitOperationsTool {
    pub fn new() -> Self {
        Self
    }

    pub fn check_safety(command: &str, args: &[String]) -> Result<(), GitError> {
        if let Some(matched) = is_dangerous(command, args) {
            Err(GitError::DangerousCommand(format!(
                "'{}' is blocked. Add --confirm to allow.",
                matched
            )))
        } else {
            Ok(())
        }
    }
}

#[async_trait::async_trait]
impl Tool for GitOperationsTool {
    fn name(&self) -> &str {
        "git_operations"
    }

    fn description(&self) -> &str {
        "Execute git operations: status, log, branch, checkout, add, commit, push, pull, stash, diff, show"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "command".to_string(),
                param_type: ToolParamType::String,
                description: "Git subcommand (status, log, branch, checkout, add, commit, push, pull, stash, diff, show)".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "args".to_string(),
                param_type: ToolParamType::Array,
                description: "Additional arguments for the git subcommand".to_string(),
                required: false,
                default: Some(Value::Array(vec![])),
            },
            ToolParam {
                name: "working_dir".to_string(),
                param_type: ToolParamType::String,
                description: "Working directory for git command execution".to_string(),
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let command = match params.get("command").and_then(|v| v.as_str()) {
            Some(c) => c.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: command")),
        };

        let args: Vec<String> = params
            .get("args")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        let working_dir = params.get("working_dir").and_then(|v| v.as_str());

        // Safety check — bypass if --confirm flag present
        if !is_dangerous_with_confirm(&command, &args) {
            if let Err(e) = Self::check_safety(&command, &args) {
                return Ok(ToolResult::error(e.to_string()));
            }
        }

        match run_git(&command, &args, working_dir).await {
            Ok((stdout, stderr, exit_code)) => {
                let metadata = serde_json::json!({
                    "exit_code": exit_code,
                    "command": command,
                    "args": args,
                });

                if exit_code == 0 {
                    let output = if stderr.is_empty() {
                        stdout
                    } else {
                        format!("{}\n--- stderr ---\n{}", stdout, stderr)
                    };
                    Ok(ToolResult::success(output).with_metadata(metadata))
                } else {
                    let error_msg = if stderr.is_empty() {
                        format!("Git command exited with code {}", exit_code)
                    } else {
                        format!("Git command exited with code {}: {}", exit_code, stderr)
                    };
                    Ok(ToolResult::error(error_msg).with_metadata(metadata))
                }
            }
            Err(e) => Ok(ToolResult::error(format!(
                "Failed to execute git {}: {}",
                command, e
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_force_push() {
        assert!(is_dangerous("push", &["--force".to_string()]).is_some());
        assert!(is_dangerous("push", &["-f".to_string()]).is_some());
        assert!(is_dangerous("push", &["--force-with-lease".to_string()]).is_some());
    }

    #[test]
    fn blocks_reset_hard() {
        assert!(is_dangerous("reset", &["--hard".to_string()]).is_some());
    }

    #[test]
    fn blocks_clean_fd() {
        assert!(is_dangerous("clean", &["-fd".to_string()]).is_some());
        assert!(is_dangerous("clean", &["-f".to_string(), "-d".to_string()]).is_some());
    }

    #[test]
    fn allows_safe_commands() {
        assert!(is_dangerous("status", &[]).is_none());
        assert!(is_dangerous("log", &["--oneline".to_string()]).is_none());
        assert!(is_dangerous("branch", &[]).is_none());
        assert!(is_dangerous("diff", &["--staged".to_string()]).is_none());
    }

    #[test]
    fn confirm_bypasses_dangerous() {
        assert!(is_dangerous_with_confirm(
            "push",
            &["--force".to_string(), "--confirm".to_string()]
        ));
        assert!(is_dangerous_with_confirm(
            "reset",
            &["--hard".to_string(), "--yes".to_string()]
        ));
        assert!(is_dangerous_with_confirm(
            "push",
            &["-f".to_string(), "-y".to_string()]
        ));
    }

    #[test]
    fn confirm_does_not_bypass_safe() {
        // Safe commands don't trigger dangerous check, so confirm flag is irrelevant
        assert!(!is_dangerous_with_confirm(
            "status",
            &["--confirm".to_string()]
        ));
    }

    #[test]
    fn check_safety_returns_err_for_dangerous() {
        let result = GitOperationsTool::check_safety("push", &["--force".to_string()]);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), GitError::DangerousCommand(_)));
    }

    #[test]
    fn check_safety_returns_ok_for_safe() {
        let result = GitOperationsTool::check_safety("status", &[]);
        assert!(result.is_ok());
    }
}
