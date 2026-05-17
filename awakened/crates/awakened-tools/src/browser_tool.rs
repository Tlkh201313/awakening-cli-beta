//! Browser automation placeholder (Phase 2 — wire to MCP / CDP).

use std::collections::HashMap;

use anyhow::Result;
use serde_json::Value;

use crate::tool::{Tool, ToolParam, ToolParamType, ToolResult};

pub struct BrowserTool;

#[async_trait::async_trait]
impl Tool for BrowserTool {
    fn name(&self) -> &str {
        "browser"
    }

    fn description(&self) -> &str {
        "Browser control (stub — integrate cursor-ide-browser / CDP later)"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "instruction".to_string(),
            param_type: ToolParamType::String,
            description: "What the browser should do".to_string(),
            required: true,
            default: None,
        }]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let ins = params
            .get("instruction")
            .and_then(|v| v.as_str())
            .unwrap_or("(empty)");
        Ok(ToolResult::success(format!(
            "browser stub: would run — {:?}",
            ins.chars().take(200).collect::<String>()
        )))
    }
}
