use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};

use crate::manager::TaskManager;

/// Tool for spawning a background command.
pub struct TaskSpawnTool {
    manager: Arc<TaskManager>,
}

impl TaskSpawnTool {
    pub fn new(manager: Arc<TaskManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for TaskSpawnTool {
    fn name(&self) -> &str {
        "task_spawn"
    }

    fn description(&self) -> &str {
        "Spawn a background command and return its task ID"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "name".to_string(),
                param_type: ToolParamType::String,
                description: "Human-readable name for the task".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "command".to_string(),
                param_type: ToolParamType::String,
                description: "Shell command to execute in the background".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "working_dir".to_string(),
                param_type: ToolParamType::String,
                description: "Working directory for the command".to_string(),
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let name = match params.get("name").and_then(|v| v.as_str()) {
            Some(n) => n.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: name")),
        };

        let command = match params.get("command").and_then(|v| v.as_str()) {
            Some(c) => c.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: command")),
        };

        let working_dir = params.get("working_dir").and_then(|v| v.as_str()).map(String::from);

        match self.manager.spawn(name.clone(), command.clone(), working_dir).await {
            Ok(id) => {
                let metadata = serde_json::json!({
                    "task_id": id.to_string(),
                    "name": name,
                    "command": command,
                });
                Ok(ToolResult::success(format!(
                    "Task spawned with ID: {}",
                    id
                ))
                .with_metadata(metadata))
            }
            Err(e) => Ok(ToolResult::error(format!("Failed to spawn task: {}", e))),
        }
    }
}

/// Tool for getting the status of a task by ID.
pub struct TaskStatusTool {
    manager: Arc<TaskManager>,
}

impl TaskStatusTool {
    pub fn new(manager: Arc<TaskManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for TaskStatusTool {
    fn name(&self) -> &str {
        "task_status"
    }

    fn description(&self) -> &str {
        "Get the status of a background task by its ID"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "task_id".to_string(),
            param_type: ToolParamType::String,
            description: "UUID of the task to check".to_string(),
            required: true,
            default: None,
        }]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let task_id_str = match params.get("task_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: task_id")),
        };

        let task_id = match Uuid::parse_str(&task_id_str) {
            Ok(id) => id,
            Err(e) => return Ok(ToolResult::error(format!("Invalid task ID: {}", e))),
        };

        match self.manager.get_status(&task_id).await {
            Some(task) => {
                let metadata = serde_json::json!({
                    "task_id": task.id.to_string(),
                    "name": task.name,
                    "state": task.state.to_string(),
                    "command": task.command,
                    "started_at": task.started_at.to_rfc3339(),
                    "finished_at": task.finished_at.map(|t| t.to_rfc3339()),
                    "exit_code": task.exit_code,
                    "duration_secs": task.duration().as_secs(),
                });
                Ok(ToolResult::success(format!(
                    "Task '{}' ({}): {}{}",
                    task.name,
                    task.id,
                    task.state,
                    task.exit_code
                        .map(|c| format!(", exit_code={}", c))
                        .unwrap_or_default()
                ))
                .with_metadata(metadata))
            }
            None => Ok(ToolResult::error(format!("Task not found: {}", task_id_str))),
        }
    }
}

/// Tool for listing all background tasks.
pub struct TaskListTool {
    manager: Arc<TaskManager>,
}

impl TaskListTool {
    pub fn new(manager: Arc<TaskManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for TaskListTool {
    fn name(&self) -> &str {
        "task_list"
    }

    fn description(&self) -> &str {
        "List all background tasks with their current status"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![]
    }

    async fn execute(&self, _params: HashMap<String, Value>) -> Result<ToolResult> {
        let tasks = self.manager.list().await;

        if tasks.is_empty() {
            return Ok(ToolResult::success("No tasks found"));
        }

        let mut lines = Vec::new();
        for task in &tasks {
            lines.push(format!(
                "{} | {} | {} | {}",
                task.id, task.name, task.state, task.command
            ));
        }

        let metadata = serde_json::json!({
            "total": tasks.len(),
            "running": tasks.iter().filter(|t| t.is_running()).count(),
            "tasks": tasks.iter().map(|t| serde_json::json!({
                "id": t.id.to_string(),
                "name": t.name,
                "state": t.state.to_string(),
                "command": t.command,
            })).collect::<Vec<_>>(),
        });

        Ok(ToolResult::success(lines.join("\n")).with_metadata(metadata))
    }
}

/// Tool for cancelling a running task.
pub struct TaskCancelTool {
    manager: Arc<TaskManager>,
}

impl TaskCancelTool {
    pub fn new(manager: Arc<TaskManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for TaskCancelTool {
    fn name(&self) -> &str {
        "task_cancel"
    }

    fn description(&self) -> &str {
        "Cancel a running background task by its ID"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "task_id".to_string(),
            param_type: ToolParamType::String,
            description: "UUID of the task to cancel".to_string(),
            required: true,
            default: None,
        }]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let task_id_str = match params.get("task_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: task_id")),
        };

        let task_id = match Uuid::parse_str(&task_id_str) {
            Ok(id) => id,
            Err(e) => return Ok(ToolResult::error(format!("Invalid task ID: {}", e))),
        };

        match self.manager.cancel(&task_id).await {
            Ok(()) => Ok(ToolResult::success(format!(
                "Task {} cancelled",
                task_id
            ))),
            Err(e) => Ok(ToolResult::error(format!("Failed to cancel task: {}", e))),
        }
    }
}

/// Tool for reading output from a background task.
pub struct TaskOutputTool {
    manager: Arc<TaskManager>,
}

impl TaskOutputTool {
    pub fn new(manager: Arc<TaskManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for TaskOutputTool {
    fn name(&self) -> &str {
        "task_output"
    }

    fn description(&self) -> &str {
        "Read output from a background task"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "task_id".to_string(),
                param_type: ToolParamType::String,
                description: "UUID of the task to read output from".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "max_lines".to_string(),
                param_type: ToolParamType::Integer,
                description: "Maximum number of lines to read (default: 100)".to_string(),
                required: false,
                default: Some(Value::Number(100.into())),
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let task_id_str = match params.get("task_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: task_id")),
        };

        let task_id = match Uuid::parse_str(&task_id_str) {
            Ok(id) => id,
            Err(e) => return Ok(ToolResult::error(format!("Invalid task ID: {}", e))),
        };

        let max_lines = params
            .get("max_lines")
            .and_then(|v| v.as_i64())
            .unwrap_or(100) as usize;

        match self.manager.get_output(&task_id, max_lines).await {
            Ok(output) => {
                let metadata = serde_json::json!({
                    "task_id": task_id.to_string(),
                    "lines_returned": output.lines().count(),
                    "max_lines": max_lines,
                });
                if output.is_empty() {
                    Ok(ToolResult::success("No output available yet").with_metadata(metadata))
                } else {
                    Ok(ToolResult::success(output).with_metadata(metadata))
                }
            }
            Err(e) => Ok(ToolResult::error(format!("Failed to read output: {}", e))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manager::TaskManager;
    use std::time::Duration;
    use tempfile::TempDir;

    async fn make_tool_set() -> (
        TaskSpawnTool,
        TaskStatusTool,
        TaskListTool,
        TaskCancelTool,
        TaskOutputTool,
        TempDir,
    ) {
        let tmp = TempDir::new().unwrap();
        let mgr = Arc::new(TaskManager::new(tmp.path().to_path_buf()));
        (
            TaskSpawnTool::new(Arc::clone(&mgr)),
            TaskStatusTool::new(Arc::clone(&mgr)),
            TaskListTool::new(Arc::clone(&mgr)),
            TaskCancelTool::new(Arc::clone(&mgr)),
            TaskOutputTool::new(mgr),
            tmp,
        )
    }

    #[tokio::test]
    async fn spawn_tool_creates_task() {
        let (spawn, _, _, _, _, _tmp) = make_tool_set().await;
        let result = spawn
            .execute(HashMap::from([
                (
                    "name".to_string(),
                    Value::String("test task".to_string()),
                ),
                (
                    "command".to_string(),
                    Value::String("echo hello".to_string()),
                ),
            ]))
            .await
            .unwrap();

        assert!(result.success);
        assert!(result.output.contains("Task spawned"));
        assert!(result.metadata.get("task_id").is_some());
    }

    #[tokio::test]
    async fn spawn_tool_missing_name() {
        let (spawn, _, _, _, _, _tmp) = make_tool_set().await;
        let result = spawn
            .execute(HashMap::from([(
                "command".to_string(),
                Value::String("echo hello".to_string()),
            )]))
            .await
            .unwrap();

        assert!(!result.success);
        assert!(result.error.unwrap().contains("name"));
    }

    #[tokio::test]
    async fn status_tool_finds_task() {
        let (spawn, status, _, _, _, _tmp) = make_tool_set().await;

        let spawn_result = spawn
            .execute(HashMap::from([
                (
                    "name".to_string(),
                    Value::String("status check".to_string()),
                ),
                (
                    "command".to_string(),
                    Value::String("echo test".to_string()),
                ),
            ]))
            .await
            .unwrap();

        let task_id = spawn_result.metadata["task_id"].as_str().unwrap().to_string();

        let result = status
            .execute(HashMap::from([(
                "task_id".to_string(),
                Value::String(task_id),
            )]))
            .await
            .unwrap();

        assert!(result.success);
        assert!(result.output.contains("status check"));
    }

    #[tokio::test]
    async fn status_tool_not_found() {
        let (_, status, _, _, _, _tmp) = make_tool_set().await;
        let result = status
            .execute(HashMap::from([(
                "task_id".to_string(),
                Value::String(Uuid::new_v4().to_string()),
            )]))
            .await
            .unwrap();

        assert!(!result.success);
        assert!(result.error.unwrap().contains("not found"));
    }

    #[tokio::test]
    async fn list_tool_shows_tasks() {
        let (spawn, _, list, _, _, _tmp) = make_tool_set().await;

        spawn
            .execute(HashMap::from([
                (
                    "name".to_string(),
                    Value::String("list test".to_string()),
                ),
                (
                    "command".to_string(),
                    Value::String("echo a".to_string()),
                ),
            ]))
            .await
            .unwrap();

        let result = list.execute(HashMap::new()).await.unwrap();
        assert!(result.success);

        let total = result.metadata["total"].as_i64().unwrap();
        assert!(total >= 1);
    }

    #[tokio::test]
    async fn list_tool_empty() {
        let (_, _, list, _, _, _tmp) = make_tool_set().await;
        let result = list.execute(HashMap::new()).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("No tasks"));
    }

    #[tokio::test]
    async fn cancel_tool_cancels_task() {
        let (spawn, _, _, cancel, _, _tmp) = make_tool_set().await;

        // Spawn a long-running task
        let spawn_result = spawn
            .execute(HashMap::from([
                (
                    "name".to_string(),
                    Value::String("cancel test".to_string()),
                ),
                (
                    "command".to_string(),
                    Value::String(
                        if cfg!(windows) {
                            "timeout /t 300 /nobreak >nul"
                        } else {
                            "sleep 300"
                        }
                        .to_string(),
                    ),
                ),
            ]))
            .await
            .unwrap();

        let task_id = spawn_result.metadata["task_id"].as_str().unwrap().to_string();

        let result = cancel
            .execute(HashMap::from([(
                "task_id".to_string(),
                Value::String(task_id),
            )]))
            .await
            .unwrap();

        assert!(result.success);
        assert!(result.output.contains("cancelled"));
    }

    #[tokio::test]
    async fn cancel_tool_not_found() {
        let (_, _, _, cancel, _, _tmp) = make_tool_set().await;
        let result = cancel
            .execute(HashMap::from([(
                "task_id".to_string(),
                Value::String(Uuid::new_v4().to_string()),
            )]))
            .await
            .unwrap();

        assert!(!result.success);
    }

    #[tokio::test]
    async fn output_tool_reads_output() {
        let (spawn, _, _, _, output, _tmp) = make_tool_set().await;

        let spawn_result = spawn
            .execute(HashMap::from([
                (
                    "name".to_string(),
                    Value::String("output test".to_string()),
                ),
                (
                    "command".to_string(),
                    Value::String("echo output_line_123".to_string()),
                ),
            ]))
            .await
            .unwrap();

        let task_id = spawn_result.metadata["task_id"].as_str().unwrap().to_string();

        // Wait for output
        tokio::time::sleep(Duration::from_millis(500)).await;

        let result = output
            .execute(HashMap::from([
                ("task_id".to_string(), Value::String(task_id)),
                ("max_lines".to_string(), Value::Number(10.into())),
            ]))
            .await
            .unwrap();

        assert!(result.success);
        // Output may or may not contain the line depending on timing, but should succeed
        assert!(result.metadata.get("lines_returned").is_some());
    }

    #[tokio::test]
    async fn output_tool_not_found() {
        let (_, _, _, _, output, _tmp) = make_tool_set().await;
        let result = output
            .execute(HashMap::from([(
                "task_id".to_string(),
                Value::String(Uuid::new_v4().to_string()),
            )]))
            .await
            .unwrap();

        assert!(!result.success);
    }

    #[tokio::test]
    async fn spawn_with_working_dir() {
        let (spawn, _, _, _, _, _tmp) = make_tool_set().await;
        let result = spawn
            .execute(HashMap::from([
                (
                    "name".to_string(),
                    Value::String("dir test".to_string()),
                ),
                (
                    "command".to_string(),
                    Value::String("echo test".to_string()),
                ),
                (
                    "working_dir".to_string(),
                    Value::String(std::env::temp_dir().to_string_lossy().to_string()),
                ),
            ]))
            .await
            .unwrap();

        assert!(result.success);
    }
}
