use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{McpError, McpResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpConfig {
    #[serde(default)]
    pub servers: HashMap<String, McpServerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    pub transport: McpTransport,
    #[serde(default)]
    pub env: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpTransport {
    Stdio {
        command: String,
        #[serde(default)]
        args: Vec<String>,
    },
    Http {
        url: String,
        #[serde(default)]
        headers: HashMap<String, String>,
    },
}

impl McpTransport {
    pub fn stdio(command: impl Into<String>, args: Vec<String>) -> Self {
        McpTransport::Stdio {
            command: command.into(),
            args,
        }
    }

    pub fn http(url: impl Into<String>, headers: HashMap<String, String>) -> Self {
        McpTransport::Http {
            url: url.into(),
            headers,
        }
    }
}

impl McpConfig {
    pub fn new() -> Self {
        McpConfig {
            servers: HashMap::new(),
        }
    }

    pub fn load_global() -> McpResult<Self> {
        let config_path = Self::global_config_path();
        tracing::info!("Loading global MCP config from: {}", config_path.display());
        Self::load_from_path(&config_path)
    }

    pub fn load_project(project_dir: &Path) -> McpResult<Self> {
        let config_path = project_dir.join(".awakened").join("mcp.json");
        tracing::info!("Loading project MCP config from: {}", config_path.display());
        Self::load_from_path(&config_path)
    }

    pub fn load_claude_compat(project_dir: &Path) -> McpResult<Self> {
        let config_path = project_dir.join(".claude").join("mcp.json");
        tracing::info!(
            "Loading Claude-compatible MCP config from: {}",
            config_path.display()
        );
        Self::load_claude_from_path(&config_path)
    }

    pub fn merge(global: Self, project: Self, claude_compat: Option<Self>) -> Self {
        let mut merged = global;

        // Project overrides global
        for (name, server) in project.servers {
            tracing::debug!("Merging server '{}' from project config", name);
            merged.servers.insert(name, server);
        }

        // Claude compat overrides project (lowest priority of the overrides)
        if let Some(claude) = claude_compat {
            for (name, server) in claude.servers {
                tracing::debug!("Merging server '{}' from Claude config", name);
                merged.servers.insert(name, server);
            }
        }

        tracing::info!("Merged MCP config with {} servers", merged.servers.len());
        merged
    }

    pub fn global_config_path() -> PathBuf {
        directories::BaseDirs::new()
            .map(|d| d.home_dir().join(".awakened").join("mcp.json"))
            .unwrap_or_else(|| PathBuf::from(".awakened/mcp.json"))
    }

    fn load_from_path(path: &Path) -> McpResult<Self> {
        if !path.exists() {
            tracing::debug!(
                "Config file not found: {}, returning empty config",
                path.display()
            );
            return Ok(McpConfig::new());
        }

        let content = std::fs::read_to_string(path).map_err(|e| {
            McpError::ConfigError(format!(
                "Failed to read config file {}: {}",
                path.display(),
                e
            ))
        })?;

        let config: McpConfig = serde_json::from_str(&content).map_err(|e| {
            McpError::ConfigError(format!(
                "Failed to parse config file {}: {}",
                path.display(),
                e
            ))
        })?;

        tracing::info!(
            "Loaded MCP config from {} with {} servers",
            path.display(),
            config.servers.len()
        );

        Ok(config)
    }

    fn load_claude_from_path(path: &Path) -> McpResult<Self> {
        if !path.exists() {
            tracing::debug!(
                "Claude config file not found: {}, returning empty config",
                path.display()
            );
            return Ok(McpConfig::new());
        }

        let content = std::fs::read_to_string(path).map_err(|e| {
            McpError::ConfigError(format!(
                "Failed to read Claude config file {}: {}",
                path.display(),
                e
            ))
        })?;

        // Claude format: { "mcpServers": { "name": { "command": "...", "args": [...], "env": {...} } } }
        let claude_raw: serde_json::Value = serde_json::from_str(&content).map_err(|e| {
            McpError::ConfigError(format!(
                "Failed to parse Claude config file {}: {}",
                path.display(),
                e
            ))
        })?;

        let mut config = McpConfig::new();

        if let Some(mcp_servers) = claude_raw.get("mcpServers").and_then(|v| v.as_object()) {
            for (name, server_val) in mcp_servers {
                let server = Self::parse_claude_server(name, server_val)?;
                config.servers.insert(name.clone(), server);
            }
        }

        tracing::info!(
            "Loaded Claude MCP config from {} with {} servers",
            path.display(),
            config.servers.len()
        );

        Ok(config)
    }

    fn parse_claude_server(name: &str, val: &serde_json::Value) -> McpResult<McpServerConfig> {
        let command = val
            .get("command")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let args = val
            .get("args")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        let env = val
            .get("env")
            .and_then(|v| v.as_object())
            .map(|map| {
                map.iter()
                    .filter_map(|(k, v)| v.as_str().map(|vs| (k.clone(), vs.to_string())))
                    .collect()
            })
            .unwrap_or_default();

        let transport = if command.is_empty() {
            // Check for URL (HTTP transport)
            if let Some(url) = val.get("url").and_then(|v| v.as_str()) {
                let headers = val
                    .get("headers")
                    .and_then(|v| v.as_object())
                    .map(|map| {
                        map.iter()
                            .filter_map(|(k, v)| v.as_str().map(|vs| (k.clone(), vs.to_string())))
                            .collect()
                    })
                    .unwrap_or_default();
                McpTransport::Http {
                    url: url.to_string(),
                    headers,
                }
            } else {
                return Err(McpError::ConfigError(format!(
                    "Claude server '{}' has no command or url",
                    name
                )));
            }
        } else {
            McpTransport::Stdio { command, args }
        };

        Ok(McpServerConfig {
            name: name.to_string(),
            transport,
            env,
        })
    }
}

impl Default for McpConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_config_new() {
        let config = McpConfig::new();
        assert!(config.servers.is_empty());
    }

    #[test]
    fn test_mcp_transport_stdio() {
        let transport = McpTransport::stdio("node", vec!["server.js".to_string()]);
        match transport {
            McpTransport::Stdio { command, args } => {
                assert_eq!(command, "node");
                assert_eq!(args, vec!["server.js"]);
            }
            _ => panic!("Expected Stdio transport"),
        }
    }

    #[test]
    fn test_mcp_transport_http() {
        let mut headers = HashMap::new();
        headers.insert("Authorization".to_string(), "Bearer token".to_string());
        let transport = McpTransport::http("http://localhost:3000", headers);
        match transport {
            McpTransport::Http { url, headers } => {
                assert_eq!(url, "http://localhost:3000");
                assert_eq!(headers.get("Authorization").unwrap(), "Bearer token");
            }
            _ => panic!("Expected Http transport"),
        }
    }

    #[test]
    fn test_mcp_config_merge() {
        let mut global = McpConfig::new();
        global.servers.insert(
            "server1".to_string(),
            McpServerConfig {
                name: "server1".to_string(),
                transport: McpTransport::stdio("node", vec!["global.js".to_string()]),
                env: HashMap::new(),
            },
        );

        let mut project = McpConfig::new();
        project.servers.insert(
            "server1".to_string(),
            McpServerConfig {
                name: "server1".to_string(),
                transport: McpTransport::stdio("node", vec!["project.js".to_string()]),
                env: HashMap::new(),
            },
        );
        project.servers.insert(
            "server2".to_string(),
            McpServerConfig {
                name: "server2".to_string(),
                transport: McpTransport::stdio("python", vec!["server2.py".to_string()]),
                env: HashMap::new(),
            },
        );

        let merged = McpConfig::merge(global, project, None);
        assert_eq!(merged.servers.len(), 2);
        // Project overrides global for server1
        match merged.servers.get("server1").unwrap().transport {
            McpTransport::Stdio { ref args, .. } => {
                assert_eq!(args[0], "project.js");
            }
            _ => panic!("Expected Stdio"),
        }
    }

    #[test]
    fn test_claude_config_parsing() {
        let json = r#"{
            "mcpServers": {
                "filesystem": {
                    "command": "npx",
                    "args": ["-y", "@modelcontextprotocol/server-filesystem", "/tmp"],
                    "env": {"NODE_ENV": "production"}
                },
                "web": {
                    "url": "http://localhost:3000/mcp",
                    "headers": {"Authorization": "Bearer token"}
                }
            }
        }"#;

        let temp_dir = std::env::temp_dir().join("awakened_test_claude");
        let claude_dir = temp_dir.join(".claude");
        std::fs::create_dir_all(&claude_dir).unwrap();
        let config_path = claude_dir.join("mcp.json");
        std::fs::write(&config_path, json).unwrap();

        let config = McpConfig::load_claude_compat(&temp_dir).unwrap();
        assert_eq!(config.servers.len(), 2);

        let fs_server = config.servers.get("filesystem").unwrap();
        match &fs_server.transport {
            McpTransport::Stdio { command, args } => {
                assert_eq!(command, "npx");
                assert_eq!(
                    args,
                    &["-y", "@modelcontextprotocol/server-filesystem", "/tmp"]
                );
            }
            _ => panic!("Expected Stdio for filesystem"),
        }
        assert_eq!(fs_server.env.get("NODE_ENV").unwrap(), "production");

        let web_server = config.servers.get("web").unwrap();
        match &web_server.transport {
            McpTransport::Http { url, headers } => {
                assert_eq!(url, "http://localhost:3000/mcp");
                assert_eq!(headers.get("Authorization").unwrap(), "Bearer token");
            }
            _ => panic!("Expected Http for web"),
        }

        std::fs::remove_dir_all(&temp_dir).ok();
    }

    #[test]
    fn test_global_config_path() {
        let path = McpConfig::global_config_path();
        assert!(path.to_string_lossy().contains("mcp.json"));
    }
}
