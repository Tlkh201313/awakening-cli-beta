use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{McpError, McpResult};
use crate::client::McpManager;
use awakened_tools::{Tool, ToolParam, ToolParamType, ToolResult};
use std::collections::HashMap;
use std::sync::Arc;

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

pub struct McpAdapterTool {
    pub proxy: McpProxyTool,
    pub manager: Arc<tokio::sync::Mutex<McpManager>>,
}

#[async_trait::async_trait]
impl Tool for McpAdapterTool {
    fn name(&self) -> &str {
        &self.proxy.name
    }

    fn description(&self) -> &str {
        &self.proxy.description
    }

    fn parameters(&self) -> Vec<ToolParam> {
        let mut params = Vec::new();
        let schema = &self.proxy.input_schema;
        
        if let Some(props) = schema.get("properties").and_then(|p| p.as_object()) {
            let required_fields: Vec<String> = schema
                .get("required")
                .and_then(|r| r.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
                
            for (key, val) in props {
                let typ = match val.get("type").and_then(|t| t.as_str()).unwrap_or("string") {
                    "integer" => ToolParamType::Integer,
                    "number" => ToolParamType::Float,
                    "boolean" => ToolParamType::Boolean,
                    "array" => ToolParamType::Array,
                    "object" => ToolParamType::Object,
                    _ => ToolParamType::String,
                };
                
                params.push(ToolParam {
                    name: key.clone(),
                    param_type: typ,
                    description: val.get("description").and_then(|d| d.as_str()).unwrap_or("").to_string(),
                    required: required_fields.contains(key),
                    default: None,
                });
            }
        }
        params
    }

    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> anyhow::Result<ToolResult> {
        let args_val = serde_json::to_value(params)?;
        
        // McpManager execution requires locking if it's behind Mutex, but wait!
        // execute_tool takes &self. If we have Arc<Mutex<McpManager>>, we lock it.
        let manager = self.manager.lock().await;
        
        match manager.execute_tool(&self.proxy.name, args_val).await {
            Ok(output) => {
                let output_str = if output.is_string() {
                    output.as_str().unwrap().to_string()
                } else {
                    serde_json::to_string(&output).unwrap_or_default()
                };
                Ok(ToolResult::success(output_str))
            }
            Err(e) => Ok(ToolResult::error(e.to_string())),
        }
    }
}
