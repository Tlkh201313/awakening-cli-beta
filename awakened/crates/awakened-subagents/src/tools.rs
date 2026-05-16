use crate::roles::AgentRole;
use crate::spawner::SubAgentSpawner;
use awakened_tools::{Tool, ToolParam, ToolParamType, ToolResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// Tool that spawns a new subagent
pub struct SpawnAgentTool {
    pub spawner: Arc<SubAgentSpawner>,
}

#[async_trait::async_trait]
impl Tool for SpawnAgentTool {
    fn name(&self) -> &str {
        "spawn_agent"
    }

    fn description(&self) -> &str {
        "Spawn a new subagent with a specific role and tool permissions"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "name".to_string(),
                param_type: ToolParamType::String,
                description: "Name of the subagent".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "role".to_string(),
                param_type: ToolParamType::String,
                description: "Role: Planner, Reader, Reasoner, Executor, or Reviewer".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "system_prompt".to_string(),
                param_type: ToolParamType::String,
                description: "System prompt for the subagent".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "max_turns".to_string(),
                param_type: ToolParamType::Integer,
                description: "Maximum number of turns for this agent".to_string(),
                required: false,
                default: Some(serde_json::json!(10)),
            },
        ]
    }

    async fn execute(
        &self,
        params: HashMap<String, serde_json::Value>,
    ) -> anyhow::Result<ToolResult> {
        let name = params
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: name"))?
            .to_string();

        let role_str = params
            .get("role")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: role"))?;

        let role = match role_str {
            "Planner" => AgentRole::Planner,
            "Reader" => AgentRole::Reader,
            "Reasoner" => AgentRole::Reasoner,
            "Executor" => AgentRole::Executor,
            "Reviewer" => AgentRole::Reviewer,
            _ => return Ok(ToolResult::error(format!("Unknown role: {}", role_str))),
        };

        let system_prompt = params
            .get("system_prompt")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: system_prompt"))?
            .to_string();

        let max_turns = params
            .get("max_turns")
            .and_then(|v| v.as_u64())
            .unwrap_or(10) as usize;

        let context = crate::context::SubAgentContext::new(system_prompt);

        match self
            .spawner
            .spawn(name.clone(), role, context, None, max_turns)
            .await
        {
            Ok(id) => Ok(ToolResult::success(format!(
                "Spawned agent '{}' with id {}",
                name, id
            ))),
            Err(e) => Ok(ToolResult::error(e.to_string())),
        }
    }
}

/// Tool that gets the status of a subagent
pub struct AgentStatusTool {
    pub spawner: Arc<SubAgentSpawner>,
}

#[async_trait::async_trait]
impl Tool for AgentStatusTool {
    fn name(&self) -> &str {
        "agent_status"
    }

    fn description(&self) -> &str {
        "Get the status of a specific subagent"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "agent_id".to_string(),
            param_type: ToolParamType::String,
            description: "UUID of the subagent".to_string(),
            required: true,
            default: None,
        }]
    }

    async fn execute(
        &self,
        params: HashMap<String, serde_json::Value>,
    ) -> anyhow::Result<ToolResult> {
        let id_str = params
            .get("agent_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: agent_id"))?;

        let id = Uuid::parse_str(id_str)
            .map_err(|e| anyhow::anyhow!("Invalid UUID '{}': {}", id_str, e))?;

        match self.spawner.get(id).await {
            Some(agent) => {
                let status = AgentStatus {
                    id: agent.id,
                    name: agent.name.clone(),
                    role: agent.role,
                    state: agent.state,
                    current_turn: agent.current_turn,
                    max_turns: agent.max_turns,
                    result: agent.result.clone(),
                };
                let json = serde_json::to_string_pretty(&status)
                    .unwrap_or_else(|_| "Failed to serialize status".to_string());
                Ok(ToolResult::success(json))
            }
            None => Ok(ToolResult::error(format!("Agent not found: {}", id_str))),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct AgentStatus {
    id: Uuid,
    name: String,
    role: AgentRole,
    state: crate::agent::AgentState,
    current_turn: usize,
    max_turns: usize,
    result: Option<String>,
}

/// Tool that lists all subagents
pub struct AgentListTool {
    pub spawner: Arc<SubAgentSpawner>,
}

#[async_trait::async_trait]
impl Tool for AgentListTool {
    fn name(&self) -> &str {
        "agent_list"
    }

    fn description(&self) -> &str {
        "List all subagents and their current states"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "state_filter".to_string(),
            param_type: ToolParamType::String,
            description: "Optional filter by state: Idle, Running, Blocked, Completed, Crashed"
                .to_string(),
            required: false,
            default: None,
        }]
    }

    async fn execute(
        &self,
        params: HashMap<String, serde_json::Value>,
    ) -> anyhow::Result<ToolResult> {
        let agents = match params.get("state_filter").and_then(|v| v.as_str()) {
            Some(state_str) => {
                let state = match state_str {
                    "Idle" => crate::agent::AgentState::Idle,
                    "Running" => crate::agent::AgentState::Running,
                    "Blocked" => crate::agent::AgentState::Blocked,
                    "Completed" => crate::agent::AgentState::Completed,
                    "Crashed" => crate::agent::AgentState::Crashed,
                    _ => {
                        return Ok(ToolResult::error(format!(
                            "Unknown state filter: {}",
                            state_str
                        )))
                    }
                };
                self.spawner.list_by_state(state).await
            }
            None => self.spawner.list().await,
        };

        let entries: Vec<AgentListEntry> = agents
            .into_iter()
            .map(|a| AgentListEntry {
                id: a.id,
                name: a.name,
                role: a.role,
                state: a.state,
                current_turn: a.current_turn,
                max_turns: a.max_turns,
            })
            .collect();

        let json = serde_json::to_string_pretty(&entries)
            .unwrap_or_else(|_| "Failed to serialize list".to_string());
        Ok(ToolResult::success(json))
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct AgentListEntry {
    id: Uuid,
    name: String,
    role: AgentRole,
    state: crate::agent::AgentState,
    current_turn: usize,
    max_turns: usize,
}

/// Tool that sends a message to a subagent
pub struct AgentMessageTool {
    pub spawner: Arc<SubAgentSpawner>,
}

#[async_trait::async_trait]
impl Tool for AgentMessageTool {
    fn name(&self) -> &str {
        "agent_message"
    }

    fn description(&self) -> &str {
        "Send a message to a running subagent"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "agent_id".to_string(),
                param_type: ToolParamType::String,
                description: "UUID of the subagent".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "message".to_string(),
                param_type: ToolParamType::String,
                description: "Message to send".to_string(),
                required: true,
                default: None,
            },
        ]
    }

    async fn execute(
        &self,
        params: HashMap<String, serde_json::Value>,
    ) -> anyhow::Result<ToolResult> {
        let id_str = params
            .get("agent_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: agent_id"))?;

        let id = Uuid::parse_str(id_str)
            .map_err(|e| anyhow::anyhow!("Invalid UUID '{}': {}", id_str, e))?;

        let message = params
            .get("message")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: message"))?
            .to_string();

        match self.spawner.send_message(id, message).await {
            Ok(()) => Ok(ToolResult::success("Message delivered successfully")),
            Err(e) => Ok(ToolResult::error(e.to_string())),
        }
    }
}

/// Tool that terminates a subagent
pub struct AgentTerminateTool {
    pub spawner: Arc<SubAgentSpawner>,
}

#[async_trait::async_trait]
impl Tool for AgentTerminateTool {
    fn name(&self) -> &str {
        "agent_terminate"
    }

    fn description(&self) -> &str {
        "Terminate a running subagent"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "agent_id".to_string(),
            param_type: ToolParamType::String,
            description: "UUID of the subagent to terminate".to_string(),
            required: true,
            default: None,
        }]
    }

    async fn execute(
        &self,
        params: HashMap<String, serde_json::Value>,
    ) -> anyhow::Result<ToolResult> {
        let id_str = params
            .get("agent_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: agent_id"))?;

        let id = Uuid::parse_str(id_str)
            .map_err(|e| anyhow::anyhow!("Invalid UUID '{}': {}", id_str, e))?;

        match self.spawner.terminate(id).await {
            Ok(()) => Ok(ToolResult::success(format!("Agent {} terminated", id_str))),
            Err(e) => Ok(ToolResult::error(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_spawner() -> Arc<SubAgentSpawner> {
        Arc::new(SubAgentSpawner::new())
    }

    #[tokio::test]
    async fn test_spawn_agent_tool() {
        let spawner = make_spawner();
        let tool = SpawnAgentTool {
            spawner: spawner.clone(),
        };

        let mut params = HashMap::new();
        params.insert("name".to_string(), serde_json::json!("test-agent"));
        params.insert("role".to_string(), serde_json::json!("Reader"));
        params.insert(
            "system_prompt".to_string(),
            serde_json::json!("You are a reader"),
        );
        params.insert("max_turns".to_string(), serde_json::json!(5));

        let result = tool.execute(params).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("Spawned agent"));
        assert!(spawner.running_count().await == 1);
    }

    #[tokio::test]
    async fn test_spawn_agent_tool_invalid_role() {
        let spawner = make_spawner();
        let tool = SpawnAgentTool {
            spawner: spawner.clone(),
        };

        let mut params = HashMap::new();
        params.insert("name".to_string(), serde_json::json!("test"));
        params.insert("role".to_string(), serde_json::json!("InvalidRole"));
        params.insert(
            "system_prompt".to_string(),
            serde_json::json!("test"),
        );

        let result = tool.execute(params).await.unwrap();
        assert!(!result.success);
        assert!(result.error.as_ref().unwrap().contains("Unknown role"));
    }

    #[tokio::test]
    async fn test_agent_status_tool() {
        let spawner = make_spawner();
        let id = spawner
            .spawn(
                "status-test".to_string(),
                AgentRole::Reader,
                crate::context::SubAgentContext::new("test".to_string()),
                None,
                5,
            )
            .await
            .unwrap();

        let tool = AgentStatusTool {
            spawner: spawner.clone(),
        };
        let mut params = HashMap::new();
        params.insert("agent_id".to_string(), serde_json::json!(id.to_string()));

        let result = tool.execute(params).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("status-test"));
    }

    #[tokio::test]
    async fn test_agent_status_tool_not_found() {
        let spawner = make_spawner();
        let tool = AgentStatusTool {
            spawner: spawner.clone(),
        };
        let mut params = HashMap::new();
        params.insert(
            "agent_id".to_string(),
            serde_json::json!(Uuid::nil().to_string()),
        );

        let result = tool.execute(params).await.unwrap();
        assert!(!result.success);
        assert!(result.error.as_ref().unwrap().contains("not found"));
    }

    #[tokio::test]
    async fn test_agent_list_tool() {
        let spawner = make_spawner();
        spawner
            .spawn(
                "a1".to_string(),
                AgentRole::Reader,
                crate::context::SubAgentContext::new("test".to_string()),
                None,
                5,
            )
            .await
            .unwrap();

        let tool = AgentListTool {
            spawner: spawner.clone(),
        };
        let result = tool.execute(HashMap::new()).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("a1"));
    }

    #[tokio::test]
    async fn test_agent_list_tool_with_filter() {
        let spawner = make_spawner();
        let id = spawner
            .spawn(
                "a1".to_string(),
                AgentRole::Reader,
                crate::context::SubAgentContext::new("test".to_string()),
                None,
                5,
            )
            .await
            .unwrap();
        spawner.terminate(id).await.unwrap();

        let tool = AgentListTool {
            spawner: spawner.clone(),
        };
        let mut params = HashMap::new();
        params.insert("state_filter".to_string(), serde_json::json!("Completed"));

        let result = tool.execute(params).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("a1"));
    }

    #[tokio::test]
    async fn test_agent_message_tool() {
        let spawner = make_spawner();
        let id = spawner
            .spawn(
                "msg-test".to_string(),
                AgentRole::Reader,
                crate::context::SubAgentContext::new("test".to_string()),
                None,
                5,
            )
            .await
            .unwrap();

        let tool = AgentMessageTool {
            spawner: spawner.clone(),
        };
        let mut params = HashMap::new();
        params.insert("agent_id".to_string(), serde_json::json!(id.to_string()));
        params.insert("message".to_string(), serde_json::json!("hello"));

        let result = tool.execute(params).await.unwrap();
        assert!(result.success);
    }

    #[tokio::test]
    async fn test_agent_terminate_tool() {
        let spawner = make_spawner();
        let id = spawner
            .spawn(
                "term-test".to_string(),
                AgentRole::Reader,
                crate::context::SubAgentContext::new("test".to_string()),
                None,
                5,
            )
            .await
            .unwrap();

        let tool = AgentTerminateTool {
            spawner: spawner.clone(),
        };
        let mut params = HashMap::new();
        params.insert("agent_id".to_string(), serde_json::json!(id.to_string()));

        let result = tool.execute(params).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("terminated"));
    }
}
