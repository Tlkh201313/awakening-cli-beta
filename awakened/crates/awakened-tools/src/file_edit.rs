use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde_json::Value;
use similar::TextDiff;
use tokio::fs;

use crate::tool::{Tool, ToolParam, ToolParamType, ToolResult};

pub struct FileEditTool {
    base_dir: PathBuf,
}

impl FileEditTool {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    async fn resolve_path(&self, path: &str) -> Result<PathBuf> {
        if path.contains("..") {
            anyhow::bail!("Path traversal detected");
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
impl Tool for FileEditTool {
    fn name(&self) -> &str {
        "edit"
    }

    fn description(&self) -> &str {
        "Replace exactly one occurrence of old_string with new_string in a file"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "path".to_string(),
                param_type: ToolParamType::String,
                description: "File path relative to workspace".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "old_string".to_string(),
                param_type: ToolParamType::String,
                description: "Text to find (must occur exactly once)".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "new_string".to_string(),
                param_type: ToolParamType::String,
                description: "Replacement text".to_string(),
                required: true,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let path = match params.get("path").and_then(|v| v.as_str()) {
            Some(p) if !p.is_empty() => p,
            _ => return Ok(ToolResult::error("Missing path")),
        };
        let old = match params.get("old_string").and_then(|v| v.as_str()) {
            Some(s) => s,
            _ => return Ok(ToolResult::error("Missing old_string")),
        };
        let new = match params.get("new_string").and_then(|v| v.as_str()) {
            Some(s) => s,
            _ => return Ok(ToolResult::error("Missing new_string")),
        };

        let full = self.resolve_path(path).await?;
        let text = fs::read_to_string(&full)
            .await
            .with_context(|| format!("Failed to read {}", full.display()))?;

        let count = text.matches(old).count();
        if count == 0 {
            return Ok(ToolResult::error(
                "old_string not found in file".to_string(),
            ));
        }
        if count > 1 {
            return Ok(ToolResult::error(format!(
                "old_string matched {} times; must be unique",
                count
            )));
        }

        let new_text = text.replacen(old, new, 1);
        let diff = TextDiff::from_lines(&text, &new_text);
        let mut diff_view = String::new();
        for change in diff.iter_all_changes() {
            let sign = match change.tag() {
                similar::ChangeTag::Delete => "-",
                similar::ChangeTag::Insert => "+",
                similar::ChangeTag::Equal => " ",
            };
            for line in change.value().lines() {
                diff_view.push_str(sign);
                diff_view.push(' ');
                diff_view.push_str(line);
                diff_view.push('\n');
            }
        }

        fs::write(&full, &new_text)
            .await
            .with_context(|| format!("Failed to write {}", full.display()))?;

        Ok(ToolResult::success(format!(
            "Updated {}\n\nUnified diff:\n{}",
            path, diff_view
        )))
    }
}
