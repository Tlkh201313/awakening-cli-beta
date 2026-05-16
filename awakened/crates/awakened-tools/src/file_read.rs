use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde_json::Value;

use crate::tool::{Tool, ToolParam, ToolParamType, ToolResult};

/// Tool for reading file contents with path traversal protection
pub struct FileReadTool {
    base_dir: PathBuf,
}

impl FileReadTool {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    fn validate_path(&self, path: &str) -> Result<PathBuf> {
        if path.contains("..") {
            anyhow::bail!("Path traversal detected: path must not contain '..'");
        }

        let resolved = self
            .base_dir
            .join(path)
            .canonicalize()
            .with_context(|| format!("Failed to resolve path: {}", path))?;

        if !resolved.starts_with(&self.base_dir) {
            anyhow::bail!(
                "Path '{}' is outside the allowed base directory '{}'",
                resolved.display(),
                self.base_dir.display()
            );
        }

        Ok(resolved)
    }
}

#[async_trait::async_trait]
impl Tool for FileReadTool {
    fn name(&self) -> &str {
        "file_read"
    }

    fn description(&self) -> &str {
        "Read contents of a file at the given path"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "path".to_string(),
                param_type: ToolParamType::String,
                description: "Path to the file to read (relative to base directory)".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "max_lines".to_string(),
                param_type: ToolParamType::Integer,
                description: "Maximum number of lines to read (default: 1000)".to_string(),
                required: false,
                default: Some(Value::Number(1000.into())),
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let path = match params.get("path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return Ok(ToolResult::error("Missing required parameter: path")),
        };

        let max_lines = params
            .get("max_lines")
            .and_then(|v| v.as_i64())
            .unwrap_or(1000) as usize;

        let resolved = match self.validate_path(path) {
            Ok(p) => p,
            Err(e) => return Ok(ToolResult::error(e.to_string())),
        };

        if !resolved.is_file() {
            return Ok(ToolResult::error(format!(
                "Not a file: {}",
                resolved.display()
            )));
        }

        let contents = tokio::fs::read_to_string(&resolved)
            .await
            .with_context(|| format!("Failed to read file: {}", resolved.display()))?;

        let lines: Vec<&str> = contents.lines().collect();
        let total_lines = lines.len();
        let truncated = lines[..std::cmp::min(max_lines, lines.len())].join("\n");

        let metadata = serde_json::json!({
            "path": path,
            "total_lines": total_lines,
            "returned_lines": std::cmp::min(max_lines, total_lines),
            "truncated": total_lines > max_lines,
        });

        Ok(ToolResult::success(truncated).with_metadata(metadata))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_path_traversal() {
        let tool = FileReadTool::new("/tmp");
        let result = tool
            .execute(HashMap::from([(
                "path".to_string(),
                Value::String("../../etc/passwd".to_string()),
            )]))
            .await
            .unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Path traversal"));
    }

    #[tokio::test]
    async fn rejects_nonexistent_file() {
        let tool = FileReadTool::new("/tmp");
        let result = tool
            .execute(HashMap::from([(
                "path".to_string(),
                Value::String("nonexistent.txt".to_string()),
            )]))
            .await
            .unwrap();
        assert!(!result.success);
    }
}
