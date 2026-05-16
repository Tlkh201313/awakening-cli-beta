use crate::registry::SwarmRegistry;
use awakened_tools::{Tool, ToolParam, ToolParamType, ToolResult};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Tool to create a new swarm
pub struct CreateSwarmTool {
    pub registry: Arc<RwLock<SwarmRegistry>>,
}

#[async_trait::async_trait]
impl Tool for CreateSwarmTool {
    fn name(&self) -> &str {
        "swarm_create"
    }

    fn description(&self) -> &str {
        "Create a new swarm for cooperative multi-agent tasks"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "id".to_string(),
                param_type: ToolParamType::String,
                description: "Unique identifier for the new swarm".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "repo_path".to_string(),
                param_type: ToolParamType::String,
                description: "Path to the repository this swarm will operate on".to_string(),
                required: true,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> anyhow::Result<ToolResult> {
        let id = params
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: id"))?
            .to_string();

        let repo_path_str = params
            .get("repo_path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing required parameter: repo_path"))?;

        let repo_path = std::path::PathBuf::from(repo_path_str);

        let mut registry = self.registry.write().await;
        registry.create_swarm(id.clone(), repo_path);

        Ok(ToolResult::success(format!("Created swarm '{}'", id)))
    }
}

/// Tool to list active swarms
pub struct ListSwarmsTool {
    pub registry: Arc<RwLock<SwarmRegistry>>,
}

#[async_trait::async_trait]
impl Tool for ListSwarmsTool {
    fn name(&self) -> &str {
        "swarm_list"
    }

    fn description(&self) -> &str {
        "List all active swarms"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![]
    }

    async fn execute(&self, _params: HashMap<String, serde_json::Value>) -> anyhow::Result<ToolResult> {
        let registry = self.registry.read().await;
        let swarms = registry.list_swarms();
        
        let json = serde_json::to_string_pretty(&swarms)
            .unwrap_or_else(|_| "Failed to serialize swarms".to_string());
            
        Ok(ToolResult::success(json))
    }
}
