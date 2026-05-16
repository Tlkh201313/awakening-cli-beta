use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Plugin lifecycle state
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PluginState {
    Discovered,
    Installed,
    Activated,
    Running,
    Stopped,
    Error(String),
}

/// Plugin metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginInfo {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub state: PluginState,
}

/// Plugin error
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("Plugin not found: {0}")]
    NotFound(String),

    #[error("Plugin already installed: {0}")]
    AlreadyInstalled(String),

    #[error("Plugin activation failed: {0}")]
    ActivationFailed(String),

    #[error("Plugin load failed: {0}")]
    LoadFailed(String),
}

/// Core trait for all plugins
#[async_trait::async_trait]
pub trait Plugin: Send + Sync {
    /// Plugin name
    fn name(&self) -> &str;

    /// Plugin version (semver)
    fn version(&self) -> &str;

    /// Plugin description
    fn description(&self) -> &str;

    /// Install the plugin (one-time setup, download, etc.)
    async fn install(&mut self) -> Result<()>;

    /// Activate the plugin (initialize resources)
    async fn activate(&mut self) -> Result<()>;

    /// Deactivate the plugin (cleanup resources)
    async fn deactivate(&mut self) -> Result<()>;

    /// Get plugin info
    fn info(&self) -> PluginInfo {
        PluginInfo {
            name: self.name().to_string(),
            version: self.version().to_string(),
            description: self.description().to_string(),
            author: String::new(),
            state: PluginState::Discovered,
        }
    }
}

/// Boxed trait object for dynamic plugin storage
pub type BoxedPlugin = Box<dyn Plugin>;
