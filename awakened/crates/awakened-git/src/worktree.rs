use std::collections::HashMap;

use anyhow::Result;
use serde_json::Value;

use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};

#[derive(Debug, Clone, PartialEq)]
enum WorktreeAction {
    Create,
    List,
    Delete,
}

impl WorktreeAction {
    fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "create" => Some(WorktreeAction::Create),
            "list" => Some(WorktreeAction::List),
            "delete" => Some(WorktreeAction::Delete),
            _ => None,
        }
    }
}

async fn list_worktrees(working_dir: Option<&str>) -> Result<ToolResult> {
    let mut cmd = tokio::process::Command::new("git");
    cmd.args(["worktree", "list", "--porcelain"]);
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }

    let output = cmd.output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let exit_code = output.status.code().unwrap_or(-1);

    if exit_code != 0 {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return Ok(ToolResult::error(format!(
            "Failed to list worktrees: {}",
            stderr
        )));
    }

    let worktrees: Vec<serde_json::Value> = stdout
        .lines()
        .filter(|line| line.starts_with("worktree "))
        .map(|line| {
            let path = line.strip_prefix("worktree ").unwrap_or(line);
            serde_json::json!({ "path": path })
        })
        .collect();

    let metadata = serde_json::json!({
        "count": worktrees.len(),
        "worktrees": worktrees,
    });

    Ok(ToolResult::success(stdout).with_metadata(metadata))
}

async fn create_worktree(
    branch: Option<&str>,
    path: Option<&str>,
    working_dir: Option<&str>,
) -> Result<ToolResult> {
    let path = match path {
        Some(p) => p,
        None => {
            return Ok(ToolResult::error(
                "Missing required parameter: path (for create action)",
            ))
        }
    };

    let branch = match branch {
        Some(b) => b,
        None => {
            return Ok(ToolResult::error(
                "Missing required parameter: branch (for create action)",
            ))
        }
    };

    let mut cmd = tokio::process::Command::new("git");
    cmd.args(["worktree", "add", path, branch]);
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }

    let output = cmd.output().await?;
    let _stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let exit_code = output.status.code().unwrap_or(-1);

    let metadata = serde_json::json!({
        "path": path,
        "branch": branch,
        "exit_code": exit_code,
    });

    if exit_code == 0 {
        Ok(ToolResult::success(format!(
            "Worktree created at '{}' from branch '{}'",
            path, branch
        ))
        .with_metadata(metadata))
    } else {
        Ok(ToolResult::error(format!(
            "Failed to create worktree: {}",
            stderr
        ))
        .with_metadata(metadata))
    }
}

async fn delete_worktree(
    path: Option<&str>,
    working_dir: Option<&str>,
) -> Result<ToolResult> {
    let path = match path {
        Some(p) => p,
        None => {
            return Ok(ToolResult::error(
                "Missing required parameter: path (for delete action)",
            ))
        }
    };

    let mut cmd = tokio::process::Command::new("git");
    cmd.args(["worktree", "remove", path]);
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }

    let output = cmd.output().await?;
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let exit_code = output.status.code().unwrap_or(-1);

    let metadata = serde_json::json!({
        "path": path,
        "exit_code": exit_code,
    });

    if exit_code == 0 {
        Ok(ToolResult::success(format!("Worktree removed at '{}'", path))
            .with_metadata(metadata))
    } else {
        Ok(ToolResult::error(format!("Failed to remove worktree: {}", stderr))
            .with_metadata(metadata))
    }
}

pub struct GitWorktreeTool;

impl Default for GitWorktreeTool {
    fn default() -> Self {
        Self::new()
    }
}

impl GitWorktreeTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl Tool for GitWorktreeTool {
    fn name(&self) -> &str {
        "git_worktree"
    }

    fn description(&self) -> &str {
        "Manage git worktrees: create, list, and delete"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "action".to_string(),
                param_type: ToolParamType::String,
                description: "Action to perform: create, list, or delete".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "branch".to_string(),
                param_type: ToolParamType::String,
                description: "Branch name for worktree creation".to_string(),
                required: false,
                default: None,
            },
            ToolParam {
                name: "path".to_string(),
                param_type: ToolParamType::String,
                description: "Path for the worktree (required for create/delete)".to_string(),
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
        let action_str = match params.get("action").and_then(|v| v.as_str()) {
            Some(a) => a.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: action")),
        };

        let action = match WorktreeAction::from_str(&action_str) {
            Some(a) => a,
            None => {
                return Ok(ToolResult::error(format!(
                    "Invalid action '{}'. Must be one of: create, list, delete",
                    action_str
                )))
            }
        };

        let branch = params.get("branch").and_then(|v| v.as_str());
        let path = params.get("path").and_then(|v| v.as_str());
        let working_dir = params.get("working_dir").and_then(|v| v.as_str());

        match action {
            WorktreeAction::List => list_worktrees(working_dir).await,
            WorktreeAction::Create => create_worktree(branch, path, working_dir).await,
            WorktreeAction::Delete => delete_worktree(path, working_dir).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_create_action() {
        assert_eq!(
            WorktreeAction::from_str("create"),
            Some(WorktreeAction::Create)
        );
        assert_eq!(
            WorktreeAction::from_str("CREATE"),
            Some(WorktreeAction::Create)
        );
    }

    #[test]
    fn parses_list_action() {
        assert_eq!(
            WorktreeAction::from_str("list"),
            Some(WorktreeAction::List)
        );
        assert_eq!(
            WorktreeAction::from_str("LIST"),
            Some(WorktreeAction::List)
        );
    }

    #[test]
    fn parses_delete_action() {
        assert_eq!(
            WorktreeAction::from_str("delete"),
            Some(WorktreeAction::Delete)
        );
        assert_eq!(
            WorktreeAction::from_str("DELETE"),
            Some(WorktreeAction::Delete)
        );
    }

    #[test]
    fn rejects_invalid_action() {
        assert_eq!(WorktreeAction::from_str("foo"), None);
        assert_eq!(WorktreeAction::from_str("add"), None);
        assert_eq!(WorktreeAction::from_str("remove"), None);
    }

    #[test]
    fn action_equality() {
        assert_eq!(WorktreeAction::Create, WorktreeAction::Create);
        assert_ne!(WorktreeAction::Create, WorktreeAction::List);
    }
}
