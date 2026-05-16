use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{McpError, McpResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpProxyTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub server_name: String,
    pub tool_name: String,
}

impl McpProxyTool {
    pub fn new(
        name: String,
        description: String,
        input_schema: Value,
        server_name: String,
        tool_name: String,
    ) -> Self {
        McpProxyTool {
            name,
            description,
            input_schema,
            server_name,
            tool_name,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn schema(&self) -> &Value {
        &self.input_schema
    }

    pub async fn execute(&self, _args: Value) -> McpResult<Value> {
        tracing::debug!(
            "Executing MCP tool '{}:{}' (proxy)",
            self.server_name,
            self.tool_name
        );

        Err(McpError::ToolExecutionFailed(
            "McpProxyTool::execute requires access to McpManager".to_string(),
        ))
    }
}
