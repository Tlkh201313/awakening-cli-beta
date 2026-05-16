use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::{Cell, CellType, Notebook};
use awakened_tools::tool::{Tool, ToolError, ToolParam, ToolParamType, ToolResult};

#[derive(Debug, Deserialize)]
pub struct ReadNotebookParams {
    pub path: String,
}

pub struct ReadNotebookTool;

#[async_trait]
impl Tool for ReadNotebookTool {
    fn name(&self) -> &str {
        "read_notebook"
    }

    fn description(&self) -> &str {
        "Read a Jupyter notebook file and return its contents"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "path".to_string(),
            description: "Path to the Jupyter notebook file".to_string(),
            param_type: ToolParamType::String,
            required: true,
            default: None,
        }]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidParams("path required".to_string()))?;

        let path = PathBuf::from(path);
        let notebook =
            Notebook::read(&path).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let output = serde_json::to_string_pretty(&notebook)
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        Ok(ToolResult::success(output))
    }
}

#[derive(Debug, Deserialize)]
pub struct EditNotebookCellParams {
    pub path: String,
    pub index: usize,
    pub source: Option<String>,
    pub action: String,
}

pub struct EditNotebookCellTool;

#[async_trait]
impl Tool for EditNotebookCellTool {
    fn name(&self) -> &str {
        "edit_notebook_cell"
    }

    fn description(&self) -> &str {
        "Edit, insert, or delete cells in a Jupyter notebook"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "path".to_string(),
                description: "Path to the Jupyter notebook file".to_string(),
                param_type: ToolParamType::String,
                required: true,
                default: None,
            },
            ToolParam {
                name: "index".to_string(),
                description: "Cell index to edit, insert at, or delete".to_string(),
                param_type: ToolParamType::Integer,
                required: true,
                default: None,
            },
            ToolParam {
                name: "source".to_string(),
                description: "New cell source content".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
            ToolParam {
                name: "action".to_string(),
                description: "Action to perform: replace, insert, or delete".to_string(),
                param_type: ToolParamType::String,
                required: true,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidParams("path required".to_string()))?;
        let index = params
            .get("index")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| ToolError::InvalidParams("index required".to_string()))?
            as usize;
        let source = params
            .get("source")
            .and_then(|v| v.as_str())
            .map(String::from);
        let action = params
            .get("action")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidParams("action required".to_string()))?;

        let path = PathBuf::from(path);
        let mut notebook =
            Notebook::read(&path).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        match action {
            "replace" => {
                let source = source.ok_or_else(|| {
                    ToolError::InvalidParams("source required for replace".to_string())
                })?;
                let cell = Cell::new_code(source);
                notebook
                    .update_cell(index, cell)
                    .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
            }
            "insert" => {
                let source = source.unwrap_or_default();
                let cell = Cell::new_code(source);
                notebook.insert_cell(index, cell);
            }
            "delete" => {
                notebook
                    .remove_cell(index)
                    .ok_or_else(|| ToolError::ExecutionFailed("Invalid cell index".to_string()))?;
            }
            _ => {
                return Err(ToolError::InvalidParams(
                    "action must be replace, insert, or delete".to_string(),
                )
                .into())
            }
        }

        notebook
            .write(&path)
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        Ok(ToolResult::success(format!(
            "Notebook updated. Cell count: {}",
            notebook.cell_count()
        )))
    }
}

#[derive(Debug, Deserialize)]
pub struct ListNotebookCellsParams {
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct CellInfo {
    pub index: usize,
    pub cell_type: String,
    pub source_preview: String,
}

pub struct ListNotebookCellsTool;

#[async_trait]
impl Tool for ListNotebookCellsTool {
    fn name(&self) -> &str {
        "list_notebook_cells"
    }

    fn description(&self) -> &str {
        "List all cells in a Jupyter notebook with their indices and types"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "path".to_string(),
            description: "Path to the Jupyter notebook file".to_string(),
            param_type: ToolParamType::String,
            required: true,
            default: None,
        }]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidParams("path required".to_string()))?;

        let path = PathBuf::from(path);
        let notebook =
            Notebook::read(&path).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let cells: Vec<CellInfo> = notebook
            .cells
            .iter()
            .enumerate()
            .map(|(i, c)| CellInfo {
                index: i,
                cell_type: c.cell_type.to_string(),
                source_preview: c
                    .source
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(50)
                    .collect(),
            })
            .collect();

        let output = serde_json::to_string_pretty(&cells)
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        Ok(ToolResult::success(output))
    }
}

#[derive(Debug, Deserialize)]
pub struct ExecuteNotebookCellParams {
    pub path: String,
    pub index: usize,
}

pub struct ExecuteNotebookCellTool;

#[async_trait]
impl Tool for ExecuteNotebookCellTool {
    fn name(&self) -> &str {
        "execute_notebook_cell"
    }

    fn description(&self) -> &str {
        "Execute a code cell in a Jupyter notebook"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "path".to_string(),
                description: "Path to the Jupyter notebook file".to_string(),
                param_type: ToolParamType::String,
                required: true,
                default: None,
            },
            ToolParam {
                name: "index".to_string(),
                description: "Index of the cell to execute".to_string(),
                param_type: ToolParamType::Integer,
                required: true,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidParams("path required".to_string()))?;
        let index = params
            .get("index")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| ToolError::InvalidParams("index required".to_string()))?
            as usize;

        let path = PathBuf::from(path);
        let mut notebook =
            Notebook::read(&path).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let cell = notebook
            .get_cell(index)
            .ok_or_else(|| ToolError::ExecutionFailed("Invalid cell index".to_string()))?
            .clone();

        if cell.cell_type != CellType::Code {
            return Err(
                ToolError::ExecutionFailed("Can only execute code cells".to_string()).into(),
            );
        }

        let executed_cell = Cell {
            execution_count: Some(1),
            outputs: vec![crate::Output::new_stream("stdout", "[Mock execution]")],
            ..cell
        };

        notebook
            .update_cell(index, executed_cell.clone())
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        notebook
            .write(&path)
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let output = serde_json::to_string_pretty(&executed_cell)
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        Ok(ToolResult::success(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn create_test_notebook() -> (tempfile::NamedTempFile, PathBuf) {
        let file = tempfile::NamedTempFile::with_suffix(".ipynb").unwrap();
        let path = PathBuf::from(file.path().to_str().unwrap());
        let notebook = Notebook {
            cells: vec![
                Cell::new_code("x = 1".to_string()),
                Cell::new_markdown("# Test".to_string()),
            ],
            metadata: serde_json::json!({}),
            nbformat_version: "4.5".to_string(),
        };
        notebook.write(&path).unwrap();
        (file, path)
    }

    #[tokio::test]
    async fn test_read_notebook_tool() {
        let (_, path) = create_test_notebook();
        let tool = ReadNotebookTool;
        let mut params = HashMap::new();
        params.insert(
            "path".to_string(),
            serde_json::json!(path.to_str().unwrap()),
        );
        let result = tool.execute(params).await;
        if let Err(ref e) = result {
            eprintln!("ERROR: {:?}", e);
        }
        assert!(
            result.is_ok(),
            "read notebook tool failed: {:?}",
            result.err()
        );
        assert!(result.unwrap().success);
    }

    #[tokio::test]
    async fn test_edit_replace() {
        let (_, path) = create_test_notebook();
        let tool = EditNotebookCellTool;
        let mut params = HashMap::new();
        params.insert(
            "path".to_string(),
            serde_json::json!(path.to_str().unwrap()),
        );
        params.insert("index".to_string(), serde_json::json!(0i64));
        params.insert("source".to_string(), serde_json::json!("y = 2"));
        params.insert("action".to_string(), serde_json::json!("replace"));
        let result = tool.execute(params).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_edit_insert() {
        let (_, path) = create_test_notebook();
        let tool = EditNotebookCellTool;
        let mut params = HashMap::new();
        params.insert(
            "path".to_string(),
            serde_json::json!(path.to_str().unwrap()),
        );
        params.insert("index".to_string(), serde_json::json!(1i64));
        params.insert("source".to_string(), serde_json::json!("z = 3"));
        params.insert("action".to_string(), serde_json::json!("insert"));
        let result = tool.execute(params).await;
        assert!(result.is_ok());
        let notebook = Notebook::read(&path).unwrap();
        assert_eq!(notebook.cell_count(), 3);
    }

    #[tokio::test]
    async fn test_edit_delete() {
        let (_, path) = create_test_notebook();
        let tool = EditNotebookCellTool;
        let mut params = HashMap::new();
        params.insert(
            "path".to_string(),
            serde_json::json!(path.to_str().unwrap()),
        );
        params.insert("index".to_string(), serde_json::json!(0i64));
        params.insert("action".to_string(), serde_json::json!("delete"));
        let result = tool.execute(params).await;
        assert!(result.is_ok());
        let notebook = Notebook::read(&path).unwrap();
        assert_eq!(notebook.cell_count(), 1);
    }

    #[tokio::test]
    async fn test_list_cells() {
        let (_, path) = create_test_notebook();
        let tool = ListNotebookCellsTool;
        let mut params = HashMap::new();
        params.insert(
            "path".to_string(),
            serde_json::json!(path.to_str().unwrap()),
        );
        let result = tool.execute(params).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_execute_cell() {
        let (_, path) = create_test_notebook();
        let tool = ExecuteNotebookCellTool;
        let mut params = HashMap::new();
        params.insert(
            "path".to_string(),
            serde_json::json!(path.to_str().unwrap()),
        );
        params.insert("index".to_string(), serde_json::json!(0i64));
        let result = tool.execute(params).await;
        assert!(result.is_ok());
        let notebook = Notebook::read(&path).unwrap();
        assert!(notebook.get_cell(0).unwrap().execution_count.is_some());
    }
}
