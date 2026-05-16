use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

/// Parameter types for tool definitions
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ToolParamType {
    String,
    Integer,
    Float,
    Boolean,
    Array,
    Object,
}

impl fmt::Display for ToolParamType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ToolParamType::String => write!(f, "string"),
            ToolParamType::Integer => write!(f, "integer"),
            ToolParamType::Float => write!(f, "number"),
            ToolParamType::Boolean => write!(f, "boolean"),
            ToolParamType::Array => write!(f, "array"),
            ToolParamType::Object => write!(f, "object"),
        }
    }
}

/// A parameter definition for a tool
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolParam {
    pub name: String,
    pub param_type: ToolParamType,
    pub description: String,
    pub required: bool,
    pub default: Option<serde_json::Value>,
}

/// Tool execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub success: bool,
    pub output: String,
    pub error: Option<String>,
    pub metadata: serde_json::Value,
}

impl ToolResult {
    pub fn success(output: impl Into<String>) -> Self {
        Self {
            success: true,
            output: output.into(),
            error: None,
            metadata: serde_json::json!({}),
        }
    }

    pub fn error(error: impl Into<String>) -> Self {
        Self {
            success: false,
            output: String::new(),
            error: Some(error.into()),
            metadata: serde_json::json!({}),
        }
    }

    pub fn with_metadata(mut self, metadata: serde_json::Value) -> Self {
        self.metadata = metadata;
        self
    }
}

/// Tool execution error
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("Tool not found: {0}")]
    NotFound(String),

    #[error("Invalid parameters: {0}")]
    InvalidParams(String),

    #[error("Execution failed: {0}")]
    ExecutionFailed(String),

    #[error("Timeout exceeded")]
    Timeout,
}

/// Core trait for all tools
#[async_trait::async_trait]
pub trait Tool: Send + Sync {
    /// Tool name (unique identifier)
    fn name(&self) -> &str;

    /// Human-readable description
    fn description(&self) -> &str;

    /// Parameter schema
    fn parameters(&self) -> Vec<ToolParam>;

    /// Execute the tool with given parameters
    async fn execute(&self, params: HashMap<String, serde_json::Value>) -> Result<ToolResult>;
}

/// Boxed trait object for dynamic tool storage
pub type BoxedTool = Box<dyn Tool>;
