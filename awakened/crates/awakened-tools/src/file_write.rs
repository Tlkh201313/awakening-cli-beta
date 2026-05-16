use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::tool::{Tool, ToolParam, ToolParamType, ToolResult};

/// Tool for writing content to files with path traversal protection
pub struct FileWriteTool {
    base_dir: PathBuf,
}

impl FileWriteTool {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    async fn validate_path(&self, path: &str) -> Result<PathBuf> {
        if path.contains("..") {
            anyhow::bail!("Path traversal detected: path must not contain '..'");
        }

        let resolved = self.base_dir.join(path);

        if let Some(parent) = resolved.parent() {
            tokio::fs::create_dir_all(parent).await.with_context(|| {
                format!("Failed to create parent directory: {}", parent.display())
            })?;
        }

        let canonical_base = self.base_dir.canonicalize().with_context(|| {
            format!(
                "Failed to resolve base directory: {}",
                self.base_dir.display()
            )
        })?;

        let canonical_parent = resolved
            .parent()
            .context("Cannot determine parent directory")?
            .canonicalize()
            .with_context(|| format!("Failed to resolve parent directory: {}", path))?;

        // Re-verify after create_dir_all to prevent TOCTOU race
        if !canonical_parent.starts_with(&canonical_base) {
            anyhow::bail!(
                "Path '{}' is outside the allowed base directory '{}'",
                path,
                self.base_dir.display()
            );
        }

        Ok(resolved)
    }
}

#[async_trait::async_trait]
impl Tool for FileWriteTool {
    fn name(&self) -> &str {
        "file_write"
    }

    fn description(&self) -> &str {
        "Write content to a file at the given path"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "path".to_string(),
                param_type: ToolParamType::String,
                description: "Path to the file to write (relative to base directory)".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "content".to_string(),
                param_type: ToolParamType::String,
                description: "Content to write to the file".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "append".to_string(),
                param_type: ToolParamType::Boolean,
                description: "If true, append to existing file (default: false)".to_string(),
                required: false,
                default: Some(Value::Bool(false)),
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let path = match params.get("path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return Ok(ToolResult::error("Missing required parameter: path")),
        };

        let content = match params.get("content").and_then(|v| v.as_str()) {
            Some(c) => c,
            None => return Ok(ToolResult::error("Missing required parameter: content")),
        };

        let append = params
            .get("append")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let resolved = match self.validate_path(path).await {
            Ok(p) => p,
            Err(e) => return Ok(ToolResult::error(e.to_string())),
        };

        let bytes_written = if append {
            let mut file = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&resolved)
                .await
                .with_context(|| {
                    format!("Failed to open file for appending: {}", resolved.display())
                })?;

            file.write_all(content.as_bytes())
                .await
                .with_context(|| format!("Failed to write to file: {}", resolved.display()))?;

            content.len()
        } else {
            let mut file = tokio::fs::File::create(&resolved)
                .await
                .with_context(|| format!("Failed to create file: {}", resolved.display()))?;

            file.write_all(content.as_bytes())
                .await
                .with_context(|| format!("Failed to write to file: {}", resolved.display()))?;

            content.len()
        };

        let metadata = serde_json::json!({
            "path": path,
            "bytes_written": bytes_written,
            "appended": append,
        });

        Ok(ToolResult::success(format!(
            "Wrote {} bytes to {}",
            bytes_written,
            resolved.display()
        ))
        .with_metadata(metadata))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_path_traversal() {
        let tool = FileWriteTool::new("/tmp");
        let result = tool
            .execute(HashMap::from([
                (
                    "path".to_string(),
                    Value::String("../../etc/evil.txt".to_string()),
                ),
                (
                    "content".to_string(),
                    Value::String("malicious".to_string()),
                ),
            ]))
            .await
            .unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Path traversal"));
    }
}
