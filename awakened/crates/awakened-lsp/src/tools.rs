use anyhow::Result;
use async_trait::async_trait;
use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

use crate::diagnostics::DiagnosticTracker;
use crate::navigation::NavigationTool;

#[derive(Clone)]
pub struct LspDiagnosticsTool {
    pub diagnostics: Arc<DiagnosticTracker>,
}

#[async_trait]
impl Tool for LspDiagnosticsTool {
    fn name(&self) -> &str {
        "lsp_diagnostics"
    }

    fn description(&self) -> &str {
        "Get LSP diagnostics for a file or all files"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "file".into(),
            param_type: ToolParamType::String,
            description: "File URI to get diagnostics for (omit for all files)".into(),
            required: false,
            default: None,
        }]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult> {
        let file = params.get("file").and_then(|v| v.as_str());

        match file {
            Some(f) => {
                let diags = self.diagnostics.get_diagnostics(f);
                let errors = self.diagnostics.get_errors_only(f);
                let warnings = self.diagnostics.get_warnings_only(f);

                Ok(
                    ToolResult::success(serde_json::to_string_pretty(&diags).unwrap_or_default())
                        .with_metadata(json!({
                            "file": f,
                            "total": diags.len(),
                            "errors": errors.len(),
                            "warnings": warnings.len(),
                        })),
                )
            }
            None => {
                let all = self.diagnostics.get_all_diagnostics();
                let total: usize = all.values().map(|v| v.len()).sum();
                Ok(
                    ToolResult::success(serde_json::to_string_pretty(&all).unwrap_or_default())
                        .with_metadata(json!({
                            "files": all.len(),
                            "total": total,
                        })),
                )
            }
        }
    }
}

#[derive(Clone)]
pub struct LspGoToDefTool {
    pub navigation: Arc<NavigationTool>,
}

#[async_trait]
impl Tool for LspGoToDefTool {
    fn name(&self) -> &str {
        "lsp_go_to_definition"
    }

    fn description(&self) -> &str {
        "Go to definition at the given position"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "file".into(),
                param_type: ToolParamType::String,
                description: "File URI".into(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "line".into(),
                param_type: ToolParamType::Integer,
                description: "Line number (0-based)".into(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "column".into(),
                param_type: ToolParamType::Integer,
                description: "Column number (0-based)".into(),
                required: true,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult> {
        let file = params
            .get("file")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: file"))?;
        let line = params
            .get("line")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: line"))?
            as u32;
        let column = params
            .get("column")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: column"))?
            as u32;

        let locations = self.navigation.go_to_definition(file, line, column)?;
        Ok(
            ToolResult::success(serde_json::to_string_pretty(&locations).unwrap_or_default())
                .with_metadata(json!({ "count": locations.len() })),
        )
    }
}

#[derive(Clone)]
pub struct LspFindRefsTool {
    pub navigation: Arc<NavigationTool>,
}

#[async_trait]
impl Tool for LspFindRefsTool {
    fn name(&self) -> &str {
        "lsp_find_references"
    }

    fn description(&self) -> &str {
        "Find all references to the symbol at the given position"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "file".into(),
                param_type: ToolParamType::String,
                description: "File URI".into(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "line".into(),
                param_type: ToolParamType::Integer,
                description: "Line number (0-based)".into(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "column".into(),
                param_type: ToolParamType::Integer,
                description: "Column number (0-based)".into(),
                required: true,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult> {
        let file = params
            .get("file")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: file"))?;
        let line = params
            .get("line")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: line"))?
            as u32;
        let column = params
            .get("column")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: column"))?
            as u32;

        let locations = self.navigation.find_references(file, line, column)?;
        Ok(
            ToolResult::success(serde_json::to_string_pretty(&locations).unwrap_or_default())
                .with_metadata(json!({ "count": locations.len() })),
        )
    }
}

#[derive(Clone)]
pub struct LspCallHierarchyTool {
    pub navigation: Arc<NavigationTool>,
}

#[async_trait]
impl Tool for LspCallHierarchyTool {
    fn name(&self) -> &str {
        "lsp_call_hierarchy"
    }

    fn description(&self) -> &str {
        "Get call hierarchy (incoming/outgoing calls) at the given position"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "file".into(),
                param_type: ToolParamType::String,
                description: "File URI".into(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "line".into(),
                param_type: ToolParamType::Integer,
                description: "Line number (0-based)".into(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "column".into(),
                param_type: ToolParamType::Integer,
                description: "Column number (0-based)".into(),
                required: true,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult> {
        let file = params
            .get("file")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: file"))?;
        let line = params
            .get("line")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: line"))?
            as u32;
        let column = params
            .get("column")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: column"))?
            as u32;

        let items = self.navigation.get_call_hierarchy(file, line, column)?;
        Ok(
            ToolResult::success(serde_json::to_string_pretty(&items).unwrap_or_default())
                .with_metadata(json!({ "count": items.len() })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_params() -> HashMap<String, serde_json::Value> {
        HashMap::new()
    }

    #[allow(dead_code)]
    fn position_params(file: &str, line: u64, column: u64) -> HashMap<String, serde_json::Value> {
        let mut m = HashMap::new();
        m.insert("file".into(), json!(file));
        m.insert("line".into(), json!(line));
        m.insert("column".into(), json!(column));
        m
    }

    #[tokio::test]
    async fn test_diagnostics_tool_all_files() {
        let tracker = Arc::new(DiagnosticTracker::new());
        let tool = LspDiagnosticsTool {
            diagnostics: tracker,
        };
        let result = tool.execute(empty_params()).await.unwrap();
        assert!(result.success);
        let meta: serde_json::Value = result.metadata;
        assert_eq!(meta["files"], 0);
        assert_eq!(meta["total"], 0);
    }

    #[tokio::test]
    async fn test_diagnostics_tool_specific_file() {
        let tracker = Arc::new(DiagnosticTracker::new());
        let tool = LspDiagnosticsTool {
            diagnostics: tracker,
        };
        let mut p = HashMap::new();
        p.insert("file".into(), json!("file:///test.rs"));
        let result = tool.execute(p).await.unwrap();
        assert!(result.success);
        let meta: serde_json::Value = result.metadata;
        assert_eq!(meta["file"], "file:///test.rs");
    }

    #[tokio::test]
    async fn test_go_to_def_tool_missing_file() {
        let nav = Arc::new(NavigationTool::new());
        let tool = LspGoToDefTool { navigation: nav };
        let result = tool.execute(empty_params()).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Missing required parameter: file"));
    }

    #[tokio::test]
    async fn test_go_to_def_tool_missing_line() {
        let nav = Arc::new(NavigationTool::new());
        let tool = LspGoToDefTool { navigation: nav };
        let mut p = HashMap::new();
        p.insert("file".into(), json!("file:///test.rs"));
        let result = tool.execute(p).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Missing required parameter: line"));
    }

    #[tokio::test]
    async fn test_go_to_def_tool_missing_column() {
        let nav = Arc::new(NavigationTool::new());
        let tool = LspGoToDefTool { navigation: nav };
        let mut p = HashMap::new();
        p.insert("file".into(), json!("file:///test.rs"));
        p.insert("line".into(), json!(10));
        let result = tool.execute(p).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Missing required parameter: column"));
    }

    #[tokio::test]
    async fn test_find_refs_tool_missing_file() {
        let nav = Arc::new(NavigationTool::new());
        let tool = LspFindRefsTool { navigation: nav };
        let result = tool.execute(empty_params()).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_call_hierarchy_tool_missing_file() {
        let nav = Arc::new(NavigationTool::new());
        let tool = LspCallHierarchyTool { navigation: nav };
        let result = tool.execute(empty_params()).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_tool_names() {
        let tracker = Arc::new(DiagnosticTracker::new());
        let nav = Arc::new(NavigationTool::new());

        assert_eq!(
            LspDiagnosticsTool {
                diagnostics: tracker.clone()
            }
            .name(),
            "lsp_diagnostics"
        );
        assert_eq!(
            LspGoToDefTool {
                navigation: nav.clone()
            }
            .name(),
            "lsp_go_to_definition"
        );
        assert_eq!(
            LspFindRefsTool {
                navigation: nav.clone()
            }
            .name(),
            "lsp_find_references"
        );
        assert_eq!(
            LspCallHierarchyTool { navigation: nav }.name(),
            "lsp_call_hierarchy"
        );
    }

    #[tokio::test]
    async fn test_tool_parameters_count() {
        let tracker = Arc::new(DiagnosticTracker::new());
        let nav = Arc::new(NavigationTool::new());

        assert_eq!(
            LspDiagnosticsTool {
                diagnostics: tracker.clone()
            }
            .parameters()
            .len(),
            1
        );
        assert_eq!(
            LspGoToDefTool {
                navigation: nav.clone()
            }
            .parameters()
            .len(),
            3
        );
        assert_eq!(
            LspFindRefsTool {
                navigation: nav.clone()
            }
            .parameters()
            .len(),
            3
        );
        assert_eq!(
            LspCallHierarchyTool { navigation: nav }.parameters().len(),
            3
        );
    }

    #[test]
    fn test_tool_descriptions_non_empty() {
        let tracker = Arc::new(DiagnosticTracker::new());
        let nav = Arc::new(NavigationTool::new());

        assert!(!LspDiagnosticsTool {
            diagnostics: tracker.clone()
        }
        .description()
        .is_empty());
        assert!(!LspGoToDefTool {
            navigation: nav.clone()
        }
        .description()
        .is_empty());
        assert!(!LspFindRefsTool {
            navigation: nav.clone()
        }
        .description()
        .is_empty());
        assert!(!LspCallHierarchyTool { navigation: nav }
            .description()
            .is_empty());
    }
}
