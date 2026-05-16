use std::collections::HashMap;
use std::sync::Arc;

use rmcp::model::{CallToolRequestParam, RawContent, Tool};
use rmcp::ServiceExt;
use serde_json::Value;
use tokio::sync::Mutex;

use crate::config::{McpConfig, McpServerConfig, McpTransport};
use crate::error::{McpError, McpResult};
use crate::proxy::McpProxyTool;

type McpClient = rmcp::service::RunningService<rmcp::service::RoleClient, ()>;

pub struct ServerConnection {
    pub name: String,
    pub transport: McpTransport,
    pub tools: Vec<Tool>,
    client: Option<McpClient>,
}

impl ServerConnection {
    pub fn new(name: String, transport: McpTransport) -> Self {
        ServerConnection {
            name,
            transport,
            tools: Vec::new(),
            client: None,
        }
    }

    pub fn client(&self) -> Option<&McpClient> {
        self.client.as_ref()
    }

    pub fn set_client(&mut self, client: McpClient) {
        self.client = Some(client);
    }
}

pub struct McpManager {
    pub connections: HashMap<String, Arc<Mutex<ServerConnection>>>,
    pub proxy_tools: Vec<McpProxyTool>,
}

impl McpManager {
    pub fn new() -> Self {
        McpManager {
            connections: HashMap::new(),
            proxy_tools: Vec::new(),
        }
    }

    pub async fn load_config(&mut self, config: McpConfig) -> McpResult<()> {
        tracing::info!("Loading MCP config with {} servers", config.servers.len());

        for (name, server_config) in config.servers {
            if let Err(e) = self.connect_server(&name, &server_config).await {
                tracing::warn!("Failed to connect to MCP server '{}': {}", name, e);
            }
        }

        tracing::info!(
            "MCP manager loaded with {} servers and {} tools",
            self.connections.len(),
            self.proxy_tools.len()
        );

        Ok(())
    }

    async fn connect_server(
        &mut self,
        name: &str,
        config: &McpServerConfig,
    ) -> McpResult<()> {
        tracing::info!("Connecting to MCP server '{}' via {:?}", name, config.transport);

        let connection = Arc::new(Mutex::new(ServerConnection::new(
            name.to_string(),
            config.transport.clone(),
        )));

        let (client, tools) = match &config.transport {
            McpTransport::Stdio { command, args } => {
                self.connect_stdio(name, command, args, &config.env).await?
            }
            McpTransport::Http { url, headers } => {
                self.connect_http(name, url, headers).await?
            }
        };

        {
            let mut conn = connection.lock().await;
            conn.tools = tools.clone();
            conn.set_client(client);
        }

        for tool in &tools {
            let tool_name = tool.name.to_string();
            let description = tool
                .description
                .as_ref()
                .map(|s| s.to_string())
                .unwrap_or_default();

            let input_schema: Value =
                serde_json::from_value(serde_json::to_value(tool.input_schema.as_ref()).unwrap_or_default())
                    .unwrap_or_default();

            let proxy = McpProxyTool::new(
                format!("{}:{}", name, tool_name),
                description,
                input_schema,
                name.to_string(),
                tool_name.clone(),
            );

            tracing::debug!("Registered proxy tool '{}:{}'", name, tool_name);
            self.proxy_tools.push(proxy);
        }

        self.connections.insert(name.to_string(), connection);

        Ok(())
    }

    async fn connect_stdio(
        &self,
        name: &str,
        command: &str,
        args: &[String],
        env: &HashMap<String, String>,
    ) -> McpResult<(McpClient, Vec<Tool>)> {
        tracing::info!(
            "Spawning stdio transport for '{}': {} {:?}",
            name,
            command,
            args
        );

        use rmcp::transport::TokioChildProcess;
        use tokio::process::Command;

        let mut cmd = Command::new(command);
        cmd.args(args);
        for (key, value) in env {
            cmd.env(key, value);
        }

        let transport = TokioChildProcess::new(cmd).map_err(|e| {
            McpError::TransportError(format!(
                "Failed to create stdio transport for '{}': {}",
                name, e
            ))
        })?;

        let client = ().serve(transport).await.map_err(|e| {
            McpError::ConnectionFailed(format!(
                "Failed to initialize MCP client for '{}': {}",
                name, e
            ))
        })?;

        tracing::info!("Connected to MCP server '{}' via stdio", name);

        let tools = self.discover_tools(&client).await?;

        Ok((client, tools))
    }

    async fn connect_http(
        &self,
        name: &str,
        url: &str,
        _headers: &HashMap<String, String>,
    ) -> McpResult<(McpClient, Vec<Tool>)> {
        tracing::info!("Connecting to MCP server '{}' via HTTP: {}", name, url);

        use rmcp::transport::SseClientTransport;

        let transport = SseClientTransport::start(url).await.map_err(|e| {
            McpError::ConnectionFailed(format!(
                "Failed to start SSE transport for '{}': {}",
                name, e
            ))
        })?;

        let client = ().serve(transport).await.map_err(|e| {
            McpError::ConnectionFailed(format!(
                "Failed to initialize HTTP MCP client for '{}': {}",
                name, e
            ))
        })?;

        tracing::info!("Connected to MCP server '{}' via HTTP", name);

        let tools = self.discover_tools(&client).await?;

        Ok((client, tools))
    }

    async fn discover_tools(&self, client: &McpClient) -> McpResult<Vec<Tool>> {
        let tools = client
            .list_all_tools()
            .await
            .map_err(|e| McpError::ServerError(format!("Failed to list tools: {}", e)))?;

        tracing::debug!("Discovered {} tools", tools.len());
        Ok(tools)
    }

    pub fn get_tools(&self) -> Vec<&McpProxyTool> {
        self.proxy_tools.iter().collect()
    }

    pub async fn execute_tool(
        &self,
        tool_name: &str,
        args: Value,
    ) -> McpResult<Value> {
        let parts: Vec<&str> = tool_name.splitn(2, ':').collect();
        if parts.len() != 2 {
            return Err(McpError::ToolExecutionFailed(format!(
                "Invalid tool name format: '{}'. Expected 'server_name:tool_name'",
                tool_name
            )));
        }

        let server_name = parts[0];
        let actual_tool_name = parts[1];

        let connection = self.connections.get(server_name).ok_or_else(|| {
            McpError::ServerNotFound(server_name.to_string())
        })?;

        let conn = connection.lock().await;
        let client = conn.client().ok_or_else(|| {
            McpError::ConnectionFailed(format!(
                "Server '{}' has no active connection",
                server_name
            ))
        })?;

        tracing::debug!(
            "Executing tool '{}:{}' with args: {}",
            server_name,
            actual_tool_name,
            args
        );

        let arguments = if args.is_null() {
            None
        } else {
            Some(
                serde_json::from_value(args.clone()).map_err(|e| {
                    McpError::SerializeError(e)
                })?,
            )
        };

        let param = CallToolRequestParam {
            name: std::borrow::Cow::Owned(actual_tool_name.to_string()),
            arguments,
        };

        let result = client.call_tool(param).await.map_err(|e| {
            McpError::ToolExecutionFailed(format!(
                "Tool call failed for '{}:{}': {}",
                server_name, actual_tool_name, e
            ))
        })?;

        let output = Self::extract_result(&result);

        if result.is_error == Some(true) {
            return Err(McpError::ServerError(format!(
                "Server '{}' returned error for tool '{}': {}",
                server_name, actual_tool_name, output
            )));
        }

        Ok(output)
    }

    fn extract_result(result: &rmcp::model::CallToolResult) -> Value {
        let contents: Vec<Value> = result
            .content
            .iter()
            .map(|c| match &c.raw {
                RawContent::Text(tc) => Value::String(tc.text.clone()),
                RawContent::Image(ic) => serde_json::json!({
                    "type": "image",
                    "data": ic.data,
                    "mime_type": ic.mime_type,
                }),
                RawContent::Resource(er) => serde_json::json!({
                    "type": "resource",
                    "resource": er.resource,
                }),
                RawContent::Audio(ac) => serde_json::json!({
                    "type": "audio",
                    "data": ac.data,
                    "mime_type": ac.mime_type,
                }),
            })
            .collect();

        if contents.len() == 1 {
            contents[0].clone()
        } else {
            Value::Array(contents)
        }
    }

    pub async fn disconnect(&mut self, server_name: &str) -> McpResult<()> {
        if let Some(conn_arc) = self.connections.remove(server_name) {
            let mut conn = conn_arc.lock().await;
            if let Some(client) = conn.client.take() {
                let _ = client.cancel().await;
            }
            drop(conn);
            self.proxy_tools
                .retain(|t| t.server_name != server_name);
            tracing::info!("Disconnected MCP server '{}'", server_name);
            Ok(())
        } else {
            Err(McpError::ServerNotFound(server_name.to_string()))
        }
    }

    pub async fn disconnect_all(&mut self) {
        let server_names: Vec<String> =
            self.connections.keys().cloned().collect();

        for name in server_names {
            if let Err(e) = self.disconnect(&name).await {
                tracing::warn!("Error disconnecting server '{}': {}", name, e);
            }
        }

        self.proxy_tools.clear();
        tracing::info!("Disconnected all MCP servers");
    }
}

impl Default for McpManager {
    fn default() -> Self {
        Self::new()
    }
}
