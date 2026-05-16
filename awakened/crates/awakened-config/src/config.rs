use serde::{Deserialize, Serialize};

/// Application-level configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Application name
    #[serde(default = "default_app_name")]
    pub name: String,

    /// Data directory for memory, cache, etc.
    #[serde(default = "default_data_dir")]
    pub data_dir: String,

    /// Log level
    #[serde(default = "default_log_level")]
    pub log_level: String,

    /// Enable telemetry
    #[serde(default)]
    pub telemetry: bool,
}

fn default_app_name() -> String {
    "awakened".to_string()
}

fn default_data_dir() -> String {
    ".awakened".to_string()
}

fn default_log_level() -> String {
    "info".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            name: default_app_name(),
            data_dir: default_data_dir(),
            log_level: default_log_level(),
            telemetry: false,
        }
    }
}

/// Server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Host to bind to
    #[serde(default = "default_host")]
    pub host: String,

    /// Port to listen on
    #[serde(default = "default_port")]
    pub port: u16,

    /// Maximum concurrent connections
    #[serde(default = "default_max_connections")]
    pub max_connections: usize,

    /// Request timeout in seconds
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
}

fn default_host() -> String {
    "127.0.0.1".to_string()
}

fn default_port() -> u16 {
    8080
}

fn default_max_connections() -> usize {
    100
}

fn default_timeout() -> u64 {
    30
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
            max_connections: default_max_connections(),
            timeout_secs: default_timeout(),
        }
    }
}

/// TUI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TuiConfig {
    /// Enable mouse support
    #[serde(default = "default_true")]
    pub mouse_enabled: bool,

    /// Theme name
    #[serde(default = "default_theme")]
    pub theme: String,

    /// Show status bar
    #[serde(default = "default_true")]
    pub show_status_bar: bool,

    /// History size
    #[serde(default = "default_history_size")]
    pub history_size: usize,
}

fn default_true() -> bool {
    true
}

fn default_theme() -> String {
    "default".to_string()
}

fn default_history_size() -> usize {
    1000
}

impl Default for TuiConfig {
    fn default() -> Self {
        Self {
            mouse_enabled: default_true(),
            theme: default_theme(),
            show_status_bar: default_true(),
            history_size: default_history_size(),
        }
    }
}

/// Agent configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    /// LLM provider to use (anthropic, openai, ollama, groq, etc.)
    #[serde(default = "default_provider")]
    pub provider: String,

    /// API key for the selected provider (overrides env var)
    #[serde(default)]
    pub api_key: Option<String>,

    /// Default model to use
    #[serde(default = "default_model")]
    pub model: String,

    /// Skills enabled for the agent
    #[serde(default = "default_skills")]
    pub skills: Vec<String>,

    /// Maximum tokens per turn
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,

    /// Temperature for generation
    #[serde(default = "default_temperature")]
    pub temperature: f32,

    /// Maximum concurrent sub-agents
    #[serde(default = "default_max_agents")]
    pub max_concurrent_agents: usize,

    /// Turn timeout in seconds
    #[serde(default = "default_turn_timeout")]
    pub turn_timeout_secs: u64,
}

fn default_provider() -> String {
    "anthropic".to_string()
}

fn default_model() -> String {
    "claude-sonnet-4-20250514".to_string()
}

fn default_skills() -> Vec<String> {
    Vec::new()
}

fn default_max_tokens() -> u32 {
    4096
}

fn default_temperature() -> f32 {
    0.7
}

fn default_max_agents() -> usize {
    10
}

fn default_turn_timeout() -> u64 {
    120
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            provider: default_provider(),
            api_key: None,
            model: default_model(),
            skills: default_skills(),
            max_tokens: default_max_tokens(),
            temperature: default_temperature(),
            max_concurrent_agents: default_max_agents(),
            turn_timeout_secs: default_turn_timeout(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_config_defaults() {
        let config = AppConfig::default();
        assert_eq!(config.name, "awakened");
        assert_eq!(config.data_dir, ".awakened");
        assert_eq!(config.log_level, "info");
        assert!(!config.telemetry);
    }

    #[test]
    fn test_server_config_defaults() {
        let config = ServerConfig::default();
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 8080);
        assert_eq!(config.max_connections, 100);
        assert_eq!(config.timeout_secs, 30);
    }

    #[test]
    fn test_tui_config_defaults() {
        let config = TuiConfig::default();
        assert!(config.mouse_enabled);
        assert_eq!(config.theme, "default");
        assert!(config.show_status_bar);
        assert_eq!(config.history_size, 1000);
    }

    #[test]
    fn test_agent_config_defaults() {
        let config = AgentConfig::default();
        assert_eq!(config.provider, "anthropic");
        assert!(config.api_key.is_none());
        assert_eq!(config.model, "claude-sonnet-4-20250514");
        assert!(config.skills.is_empty());
        assert_eq!(config.max_tokens, 4096);
        assert_eq!(config.temperature, 0.7);
        assert_eq!(config.max_concurrent_agents, 10);
        assert_eq!(config.turn_timeout_secs, 120);
    }

    #[test]
    fn test_config_serialization() {
        let config = crate::Config::default();
        let toml_str = toml::to_string(&config).unwrap();
        let loaded: crate::Config = toml::from_str(&toml_str).unwrap();
        assert_eq!(loaded.app.name, "awakened");
        assert_eq!(loaded.server.port, 8080);
    }

    #[test]
    fn test_config_partial_override() {
        let toml_str = r#"
[server]
port = 9999
host = "0.0.0.0"

[agent]
model = "gpt-4o"
"#;
        let config: crate::Config = toml::from_str(toml_str).unwrap();
        assert_eq!(config.server.port, 9999);
        assert_eq!(config.server.host, "0.0.0.0");
        assert_eq!(config.agent.model, "gpt-4o");
        // Defaults preserved
        assert_eq!(config.app.name, "awakened");
        assert_eq!(config.server.max_connections, 100);
    }
}
