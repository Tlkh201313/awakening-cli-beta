use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde_json::Value;
use tokio::process::Command;

use crate::tool::{Tool, ToolParam, ToolParamType, ToolResult};

/// Ripgrep-based search (requires `rg` on PATH).
pub struct FileGrepTool {
    base_dir: PathBuf,
}

impl FileGrepTool {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    fn resolve_root(&self, path: &str) -> Result<PathBuf> {
        if path.contains("..") {
            anyhow::bail!("Path traversal detected in path");
        }
        let resolved = self.base_dir.join(path);
        let canon = resolved
            .canonicalize()
            .with_context(|| format!("Failed to resolve path: {}", path))?;
        if !canon.starts_with(&self.base_dir) {
            anyhow::bail!("Path outside workspace");
        }
        Ok(canon)
    }
}

#[async_trait::async_trait]
impl Tool for FileGrepTool {
    fn name(&self) -> &str {
        "grep"
    }

    fn description(&self) -> &str {
        "Search files with ripgrep (rg). Requires rg installed."
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "pattern".to_string(),
                param_type: ToolParamType::String,
                description: "Regular expression pattern".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "path".to_string(),
                param_type: ToolParamType::String,
                description: "Directory to search (relative to workspace, default '.')".to_string(),
                required: false,
                default: Some(Value::String(".".to_string())),
            },
            ToolParam {
                name: "glob".to_string(),
                param_type: ToolParamType::String,
                description: "Optional glob filter (e.g. *.rs)".to_string(),
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let pattern = match params.get("pattern").and_then(|v| v.as_str()) {
            Some(p) if !p.is_empty() => p,
            _ => return Ok(ToolResult::error("Missing pattern")),
        };
        let rel = params
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or(".");
        let root = self.resolve_root(rel)?;
        let glob = params.get("glob").and_then(|v| v.as_str());

        let mut cmd = Command::new("rg");
        cmd.arg("--no-heading")
            .arg("--line-number")
            .arg("--color")
            .arg("never")
            .arg(pattern)
            .arg(&root);
        if let Some(g) = glob {
            cmd.args(["--glob", g]);
        }

        let out = cmd.output().await;
        match out {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                if output.status.success() || output.status.code() == Some(1) {
                    // rg exits 1 when no matches
                    let body = if stdout.is_empty() && !stderr.is_empty() {
                        stderr
                    } else {
                        stdout
                    };
                    Ok(ToolResult::success(body))
                } else {
                    Ok(ToolResult::error(format!(
                        "rg failed: {}\n{}",
                        stderr, stdout
                    )))
                }
            }
            Err(e) => Ok(ToolResult::error(format!(
                "Failed to spawn rg (is it installed?): {}",
                e
            ))),
        }
    }
}
