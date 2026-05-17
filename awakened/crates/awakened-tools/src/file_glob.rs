use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use globset::{Glob, GlobMatcher};
use serde_json::Value;
use walkdir::WalkDir;

use crate::tool::{Tool, ToolParam, ToolParamType, ToolResult};

pub struct FileGlobTool {
    base_dir: PathBuf,
}

impl FileGlobTool {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }
}

#[async_trait::async_trait]
impl Tool for FileGlobTool {
    fn name(&self) -> &str {
        "glob"
    }

    fn description(&self) -> &str {
        "List files under workspace matching a glob pattern"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "pattern".to_string(),
                param_type: ToolParamType::String,
                description: "Glob pattern (e.g. **/*.rs)".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "root".to_string(),
                param_type: ToolParamType::String,
                description: "Root directory relative to workspace (default '.')".to_string(),
                required: false,
                default: Some(Value::String(".".to_string())),
            },
            ToolParam {
                name: "limit".to_string(),
                param_type: ToolParamType::Integer,
                description: "Max files to return (default 200)".to_string(),
                required: false,
                default: Some(Value::Number(200.into())),
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let pattern = match params.get("pattern").and_then(|v| v.as_str()) {
            Some(p) if !p.is_empty() => p,
            _ => return Ok(ToolResult::error("Missing pattern")),
        };
        let rel = params
            .get("root")
            .and_then(|v| v.as_str())
            .unwrap_or(".");
        if rel.contains("..") {
            return Ok(ToolResult::error("Invalid root path"));
        }
        let root = self.base_dir.join(rel);
        let root = root
            .canonicalize()
            .with_context(|| format!("Failed to resolve root: {}", rel))?;
        if !root.starts_with(&self.base_dir) {
            return Ok(ToolResult::error("Root outside workspace"));
        }

        let limit = params
            .get("limit")
            .and_then(|v| v.as_i64())
            .unwrap_or(200) as usize;

        let matcher: GlobMatcher = Glob::new(pattern)
            .map_err(|e| anyhow::anyhow!("Invalid glob: {}", e))?
            .compile_matcher();

        let mut hits = Vec::new();
        for entry in WalkDir::new(&root).into_iter().filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let rel_path = path.strip_prefix(&self.base_dir).unwrap_or(path);
            let s = rel_path.to_string_lossy().replace('\\', "/");
            if matcher.is_match(std::path::Path::new(&s)) {
                hits.push(s);
                if hits.len() >= limit {
                    hits.push(format!("... (truncated at {} files)", limit));
                    break;
                }
            }
        }

        hits.sort();
        Ok(ToolResult::success(hits.join("\n")))
    }
}
