use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::Value;
use tokio::process::Command;

use crate::tool::{Tool, ToolParam, ToolParamType, ToolResult};

/// Dangerous command patterns that should be rejected
const DANGEROUS_PATTERNS: &[&str] = &[
    "rm -rf /",
    "rm -rf /*",
    "rm -rf ~",
    "rm -rf *",
    ":(){:|:&};:",
    "dd if=/dev/zero",
    "dd if=/dev/random",
    "mkfs",
    "fdisk",
    "parted",
    "format c:",
    "del /s /q",
    "rmdir /s /q",
    "> /dev/sda",
    "> /dev/hda",
    "nc -e",
    "ncat -e",
    "eval ",
];

/// Tool for executing shell commands with timeout and security checks
pub struct BashExecTool {
    allowed_dirs: Vec<PathBuf>,
}

impl BashExecTool {
    pub fn new(allowed_dirs: Vec<PathBuf>) -> Self {
        Self { allowed_dirs }
    }

    /// Check if a command contains dangerous patterns
    fn is_dangerous(&self, command: &str) -> Option<&'static str> {
        let lower = command.to_lowercase();
        DANGEROUS_PATTERNS
            .iter()
            .find(|&&p| lower.contains(p))
            .copied()
    }

    /// Validate working directory
    fn validate_working_dir(&self, dir: &str) -> Result<PathBuf> {
        if dir.contains("..") {
            anyhow::bail!("Path traversal detected in working directory: must not contain '..'");
        }

        let resolved = PathBuf::from(dir)
            .canonicalize()
            .with_context(|| format!("Failed to resolve working directory: {}", dir))?;

        if !self.allowed_dirs.is_empty() {
            let allowed = self
                .allowed_dirs
                .iter()
                .any(|base| resolved.starts_with(base));

            if !allowed {
                anyhow::bail!(
                    "Working directory '{}' is not in allowed directories",
                    resolved.display()
                );
            }
        }

        Ok(resolved)
    }
}

#[async_trait::async_trait]
impl Tool for BashExecTool {
    fn name(&self) -> &str {
        "bash_exec"
    }

    fn description(&self) -> &str {
        "Execute a shell command with timeout"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "command".to_string(),
                param_type: ToolParamType::String,
                description: "Shell command to execute".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "timeout_secs".to_string(),
                param_type: ToolParamType::Integer,
                description: "Timeout in seconds (default: 30)".to_string(),
                required: false,
                default: Some(Value::Number(30.into())),
            },
            ToolParam {
                name: "working_dir".to_string(),
                param_type: ToolParamType::String,
                description: "Working directory for command execution".to_string(),
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let command = match params.get("command").and_then(|v| v.as_str()) {
            Some(c) => c,
            None => return Ok(ToolResult::error("Missing required parameter: command")),
        };

        let timeout_secs = params
            .get("timeout_secs")
            .and_then(|v| v.as_i64())
            .unwrap_or(30) as u64;

        let working_dir = params.get("working_dir").and_then(|v| v.as_str());

        // Security: check for dangerous commands
        if let Some(pattern) = self.is_dangerous(command) {
            return Ok(ToolResult::error(format!(
                "Command rejected: contains dangerous pattern '{}'",
                pattern
            )));
        }

        // Validate working directory if provided
        let cwd = if let Some(dir) = working_dir {
            match self.validate_working_dir(dir) {
                Ok(p) => Some(p),
                Err(e) => return Ok(ToolResult::error(e.to_string())),
            }
        } else {
            None
        };

        let timeout = Duration::from_secs(timeout_secs);

        // Execute command with timeout
        let result = if cfg!(windows) {
            let mut cmd = Command::new("cmd");
            cmd.args(["/C", command]);
            if let Some(ref dir) = cwd {
                cmd.current_dir(dir);
            }
            tokio::time::timeout(timeout, cmd.output()).await
        } else {
            let mut cmd = Command::new("sh");
            cmd.args(["-c", command]);
            if let Some(ref dir) = cwd {
                cmd.current_dir(dir);
            }
            tokio::time::timeout(timeout, cmd.output()).await
        };

        match result {
            Ok(Ok(output)) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let exit_code = output.status.code().unwrap_or(-1);

                let metadata = serde_json::json!({
                    "exit_code": exit_code,
                    "timeout_secs": timeout_secs,
                    "command": command,
                });

                if output.status.success() {
                    let combined = if stderr.is_empty() {
                        stdout
                    } else {
                        format!("{}\n--- stderr ---\n{}", stdout, stderr)
                    };
                    Ok(ToolResult::success(combined).with_metadata(metadata))
                } else {
                    let error_msg = if stderr.is_empty() {
                        format!("Command exited with code {}", exit_code)
                    } else {
                        format!("Command exited with code {}: {}", exit_code, stderr)
                    };
                    Ok(ToolResult::error(error_msg).with_metadata(metadata))
                }
            }
            Ok(Err(e)) => Ok(ToolResult::error(format!(
                "Failed to execute command: {}",
                e
            ))),
            Err(_) => Ok(ToolResult::error(format!(
                "Command timed out after {} seconds",
                timeout_secs
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_dangerous_rm() {
        let tool = BashExecTool::new(vec![]);
        assert!(tool.is_dangerous("rm -rf /").is_some());
        assert!(tool.is_dangerous("rm -rf /*").is_some());
    }

    #[test]
    fn detects_fork_bomb() {
        let tool = BashExecTool::new(vec![]);
        assert!(tool.is_dangerous(":(){:|:&};:").is_some());
    }

    #[test]
    fn detects_dd() {
        let tool = BashExecTool::new(vec![]);
        assert!(tool.is_dangerous("dd if=/dev/zero of=/dev/sda").is_some());
    }

    #[test]
    fn allows_safe_command() {
        let tool = BashExecTool::new(vec![]);
        assert!(tool.is_dangerous("ls -la").is_none());
        assert!(tool.is_dangerous("echo hello").is_none());
    }

    #[tokio::test]
    async fn rejects_path_traversal_in_working_dir() {
        let tool = BashExecTool::new(vec![PathBuf::from("/tmp")]);
        let result = tool
            .execute(HashMap::from([
                ("command".to_string(), Value::String("ls".to_string())),
                (
                    "working_dir".to_string(),
                    Value::String("../../etc".to_string()),
                ),
            ]))
            .await
            .unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Path traversal"));
    }
}
