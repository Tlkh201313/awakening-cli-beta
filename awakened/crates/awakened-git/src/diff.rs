use std::collections::HashMap;

use anyhow::Result;
use serde_json::Value;

use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};

#[derive(Debug, Clone, PartialEq)]
enum DiffMode {
    Staged,
    Unstaged,
    File,
}

impl DiffMode {
    fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "staged" => Some(DiffMode::Staged),
            "unstaged" => Some(DiffMode::Unstaged),
            "file" => Some(DiffMode::File),
            _ => None,
        }
    }
}

async fn run_diff(args: &[&str], working_dir: Option<&str>) -> Result<(String, String, i32)> {
    let mut cmd = tokio::process::Command::new("git");
    cmd.arg("diff").args(args);
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }

    let output = cmd.output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let exit_code = output.status.code().unwrap_or(-1);

    Ok((stdout, stderr, exit_code))
}

pub struct GitDiffTool;

impl Default for GitDiffTool {
    fn default() -> Self {
        Self::new()
    }
}

impl GitDiffTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl Tool for GitDiffTool {
    fn name(&self) -> &str {
        "git_diff"
    }

    fn description(&self) -> &str {
        "Get git diff output for staged, unstaged, or specific file changes"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "mode".to_string(),
                param_type: ToolParamType::String,
                description: "Diff mode: staged, unstaged, or file".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "file".to_string(),
                param_type: ToolParamType::String,
                description: "File path (required when mode is 'file')".to_string(),
                required: false,
                default: None,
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
        let mode_str = match params.get("mode").and_then(|v| v.as_str()) {
            Some(m) => m.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: mode")),
        };

        let mode = match DiffMode::from_str(&mode_str) {
            Some(m) => m,
            None => {
                return Ok(ToolResult::error(format!(
                    "Invalid mode '{}'. Must be one of: staged, unstaged, file",
                    mode_str
                )))
            }
        };

        let file = params.get("file").and_then(|v| v.as_str());
        let working_dir = params.get("working_dir").and_then(|v| v.as_str());

        let (stdout, stderr, exit_code) = match mode {
            DiffMode::Staged => run_diff(&["--staged"], working_dir).await,
            DiffMode::Unstaged => run_diff(&[], working_dir).await,
            DiffMode::File => match file {
                Some(f) => run_diff(&["--", f], working_dir).await,
                None => {
                    return Ok(ToolResult::error(
                        "Missing required parameter: file (for file mode)",
                    ))
                }
            },
        }?;

        let metadata = serde_json::json!({
            "mode": mode_str,
            "file": file,
            "exit_code": exit_code,
            "has_diff": !stdout.is_empty(),
        });

        if exit_code != 0 && exit_code != 1 {
            // exit code 1 means diff found (normal), 0 means no diff
            return Ok(ToolResult::error(format!(
                "Git diff failed: {}",
                stderr
            ))
            .with_metadata(metadata));
        }

        if stdout.is_empty() {
            Ok(ToolResult::success("No changes found.").with_metadata(metadata))
        } else {
            Ok(ToolResult::success(stdout).with_metadata(metadata))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_staged_mode() {
        assert_eq!(DiffMode::from_str("staged"), Some(DiffMode::Staged));
        assert_eq!(DiffMode::from_str("STAGED"), Some(DiffMode::Staged));
    }

    #[test]
    fn parses_unstaged_mode() {
        assert_eq!(DiffMode::from_str("unstaged"), Some(DiffMode::Unstaged));
        assert_eq!(DiffMode::from_str("UNSTAGED"), Some(DiffMode::Unstaged));
    }

    #[test]
    fn parses_file_mode() {
        assert_eq!(DiffMode::from_str("file"), Some(DiffMode::File));
        assert_eq!(DiffMode::from_str("FILE"), Some(DiffMode::File));
    }

    #[test]
    fn rejects_invalid_mode() {
        assert_eq!(DiffMode::from_str("foo"), None);
        assert_eq!(DiffMode::from_str("all"), None);
        assert_eq!(DiffMode::from_str("cached"), None);
    }

    #[test]
    fn mode_equality() {
        assert_eq!(DiffMode::Staged, DiffMode::Staged);
        assert_ne!(DiffMode::Staged, DiffMode::Unstaged);
        assert_ne!(DiffMode::File, DiffMode::Staged);
    }
}
