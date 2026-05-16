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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct TestPlugin {
        name: String,
        version: String,
        desc: String,
    }

    #[async_trait::async_trait]
    impl Plugin for TestPlugin {
        fn name(&self) -> &str {
            &self.name
        }
        fn version(&self) -> &str {
            &self.version
        }
        fn description(&self) -> &str {
            &self.desc
        }
        async fn install(&mut self) -> Result<()> {
            Ok(())
        }
        async fn activate(&mut self) -> Result<()> {
            Ok(())
        }
        async fn deactivate(&mut self) -> Result<()> {
            Ok(())
        }
    }

    fn make_test_plugin(name: &str) -> TestPlugin {
        TestPlugin {
            name: name.to_string(),
            version: "1.0.0".to_string(),
            desc: "A test plugin".to_string(),
        }
    }

    #[test]
    fn test_plugin_state_equality() {
        assert_eq!(PluginState::Discovered, PluginState::Discovered);
        assert_eq!(PluginState::Running, PluginState::Running);
        assert_ne!(PluginState::Discovered, PluginState::Installed);
    }

    #[test]
    fn test_plugin_state_display_debug() {
        let s = PluginState::Error("boom".to_string());
        let dbg = format!("{:?}", s);
        assert!(dbg.contains("Error"));
    }

    #[test]
    fn test_plugin_info_fields() {
        let info = PluginInfo {
            name: "foo".to_string(),
            version: "0.1.0".to_string(),
            description: "desc".to_string(),
            author: "me".to_string(),
            state: PluginState::Activated,
        };
        assert_eq!(info.name, "foo");
        assert_eq!(info.version, "0.1.0");
        assert_eq!(info.state, PluginState::Activated);
    }

    #[test]
    fn test_plugin_info_serialization() {
        let info = PluginInfo {
            name: "foo".to_string(),
            version: "1.0.0".to_string(),
            description: "desc".to_string(),
            author: "a".to_string(),
            state: PluginState::Running,
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("foo"));
        let de: PluginInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(de.name, "foo");
        assert_eq!(de.state, PluginState::Running);
    }

    #[test]
    fn test_plugin_error_display() {
        let e = PluginError::NotFound("x".to_string());
        assert_eq!(e.to_string(), "Plugin not found: x");
        let e = PluginError::AlreadyInstalled("y".to_string());
        assert_eq!(e.to_string(), "Plugin already installed: y");
        let e = PluginError::ActivationFailed("z".to_string());
        assert_eq!(e.to_string(), "Plugin activation failed: z");
        let e = PluginError::LoadFailed("w".to_string());
        assert_eq!(e.to_string(), "Plugin load failed: w");
    }

    #[test]
    fn test_plugin_default_info() {
        let plugin = make_test_plugin("my-plugin");
        let info = plugin.info();
        assert_eq!(info.name, "my-plugin");
        assert_eq!(info.version, "1.0.0");
        assert_eq!(info.description, "A test plugin");
        assert_eq!(info.state, PluginState::Discovered);
    }

    #[test]
    fn test_boxed_plugin() {
        let plugin: BoxedPlugin = Box::new(make_test_plugin("boxed"));
        assert_eq!(plugin.name(), "boxed");
        assert_eq!(plugin.version(), "1.0.0");
    }
}
