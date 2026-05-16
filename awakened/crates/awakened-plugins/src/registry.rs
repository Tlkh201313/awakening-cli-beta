#[cfg(feature = "dynamic")]
use anyhow::Context;
use anyhow::Result;
use std::collections::HashMap;
#[cfg(feature = "dynamic")]
use wasmtime::{Engine, Module};

use crate::plugin::{PluginError, PluginInfo, PluginState};
use crate::Plugin;

/// Registry for managing plugins
pub struct PluginRegistry {
    plugins: HashMap<String, Box<dyn Plugin>>,
    states: HashMap<String, PluginState>,
    #[cfg(feature = "dynamic")]
    wasm_modules: HashMap<String, Module>,
    #[cfg(feature = "dynamic")]
    engine: Engine,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self {
            plugins: HashMap::new(),
            states: HashMap::new(),
            #[cfg(feature = "dynamic")]
            wasm_modules: HashMap::new(),
            #[cfg(feature = "dynamic")]
            engine: Engine::default(),
        }
    }

    /// Register a plugin
    pub fn register(&mut self, plugin: Box<dyn Plugin>) {
        let name = plugin.name().to_string();
        tracing::info!("Registering plugin: {} v{}", name, plugin.version());
        self.states.insert(name.clone(), PluginState::Discovered);
        self.plugins.insert(name, plugin);
    }

    /// Install a plugin
    pub async fn install(&mut self, name: &str) -> Result<()> {
        let plugin = self
            .plugins
            .get_mut(name)
            .ok_or_else(|| PluginError::NotFound(name.to_string()))?;

        if matches!(
            self.states.get(name),
            Some(PluginState::Installed)
                | Some(PluginState::Activated)
                | Some(PluginState::Running)
        ) {
            return Err(PluginError::AlreadyInstalled(name.to_string()).into());
        }

        tracing::info!("Installing plugin: {}", name);
        plugin.install().await?;
        self.states.insert(name.to_string(), PluginState::Installed);
        Ok(())
    }

    /// Activate a plugin
    pub async fn activate(&mut self, name: &str) -> Result<()> {
        let plugin = self
            .plugins
            .get_mut(name)
            .ok_or_else(|| PluginError::NotFound(name.to_string()))?;

        tracing::info!("Activating plugin: {}", name);
        plugin.activate().await?;
        self.states.insert(name.to_string(), PluginState::Activated);
        Ok(())
    }

    /// Deactivate a plugin
    pub async fn deactivate(&mut self, name: &str) -> Result<()> {
        let plugin = self
            .plugins
            .get_mut(name)
            .ok_or_else(|| PluginError::NotFound(name.to_string()))?;

        tracing::info!("Deactivating plugin: {}", name);
        plugin.deactivate().await?;
        self.states.insert(name.to_string(), PluginState::Stopped);
        Ok(())
    }

    /// Get plugin info
    pub fn info(&self, name: &str) -> Option<PluginInfo> {
        self.plugins.get(name).map(|p| {
            let mut info = p.info();
            info.state = self.states.get(name).cloned().unwrap_or_else(|| {
                tracing::warn!(
                    "Plugin '{}' has no state tracked, defaulting to Discovered",
                    name
                );
                PluginState::Discovered
            });
            info
        })
    }

    /// List all plugins
    pub fn list(&self) -> Vec<PluginInfo> {
        self.plugins
            .values()
            .map(|p| {
                let mut info = p.info();
                info.state = self.states.get(p.name()).cloned().unwrap_or_else(|| {
                    tracing::warn!(
                        "Plugin '{}' has no state tracked, defaulting to Discovered",
                        p.name()
                    );
                    PluginState::Discovered
                });
                info
            })
            .collect()
    }

    /// Get all active plugins
    pub fn active(&self) -> Vec<String> {
        self.states
            .iter()
            .filter(|(_, state)| matches!(state, PluginState::Activated | PluginState::Running))
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Check if a plugin is registered
    pub fn contains(&self, name: &str) -> bool {
        self.plugins.contains_key(name)
    }

    /// Get plugin count
    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    /// Load plugins from a directory (dynamic loading)
    #[cfg(feature = "dynamic")]
    pub async fn load_from_dir(&mut self, dir: &str) -> Result<Vec<String>> {
        use std::path::Path;

        let mut loaded = Vec::new();
        let dir_path = Path::new(dir);

        if !dir_path.exists() {
            return Ok(loaded);
        }

        let mut entries = tokio::fs::read_dir(dir_path).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("wasm") {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                tracing::info!("Loading WASM plugin from: {:?}", path);
                
                let wasm_bytes = tokio::fs::read(&path).await
                    .with_context(|| format!("Failed to read WASM file: {:?}", path))?;
                
                let module = Module::new(&self.engine, &wasm_bytes)
                    .with_context(|| format!("Failed to compile WASM module: {}", name))?;
                
                self.wasm_modules.insert(name.clone(), module);
                self.states.insert(name.clone(), PluginState::Discovered);
                
                loaded.push(name);
            }
        }

        Ok(loaded)
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::{Plugin, PluginState};
    use anyhow::Result;

    #[derive(Debug)]
    struct DummyPlugin {
        name: String,
    }

    #[async_trait::async_trait]
    impl Plugin for DummyPlugin {
        fn name(&self) -> &str {
            &self.name
        }
        fn version(&self) -> &str {
            "1.0.0"
        }
        fn description(&self) -> &str {
            "dummy"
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

    fn dummy(name: &str) -> Box<dyn Plugin> {
        Box::new(DummyPlugin {
            name: name.to_string(),
        })
    }

    #[test]
    fn test_new_registry_is_empty() {
        let reg = PluginRegistry::new();
        assert!(reg.is_empty());
        assert_eq!(reg.len(), 0);
    }

    #[test]
    fn test_register_plugin() {
        let mut reg = PluginRegistry::new();
        reg.register(dummy("alpha"));
        assert!(!reg.is_empty());
        assert_eq!(reg.len(), 1);
        assert!(reg.contains("alpha"));
    }

    #[test]
    fn test_register_multiple() {
        let mut reg = PluginRegistry::new();
        reg.register(dummy("a"));
        reg.register(dummy("b"));
        assert_eq!(reg.len(), 2);
    }

    #[tokio::test]
    async fn test_install_plugin() {
        let mut reg = PluginRegistry::new();
        reg.register(dummy("p1"));
        reg.install("p1").await.unwrap();
        let info = reg.info("p1").unwrap();
        assert_eq!(info.state, PluginState::Installed);
    }

    #[tokio::test]
    async fn test_install_not_found() {
        let mut reg = PluginRegistry::new();
        let err = reg.install("missing").await.unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[tokio::test]
    async fn test_install_already_installed() {
        let mut reg = PluginRegistry::new();
        reg.register(dummy("p1"));
        reg.install("p1").await.unwrap();
        let err = reg.install("p1").await.unwrap_err();
        assert!(err.to_string().contains("already installed"));
    }

    #[tokio::test]
    async fn test_activate_deactivate() {
        let mut reg = PluginRegistry::new();
        reg.register(dummy("p1"));
        reg.install("p1").await.unwrap();
        reg.activate("p1").await.unwrap();
        let info = reg.info("p1").unwrap();
        assert_eq!(info.state, PluginState::Activated);
        reg.deactivate("p1").await.unwrap();
        let info = reg.info("p1").unwrap();
        assert_eq!(info.state, PluginState::Stopped);
    }

    #[tokio::test]
    async fn test_activate_not_found() {
        let mut reg = PluginRegistry::new();
        let err = reg.activate("missing").await.unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[test]
    fn test_info_updates_state() {
        let mut reg = PluginRegistry::new();
        reg.register(dummy("x"));
        let info = reg.info("x").unwrap();
        assert_eq!(info.state, PluginState::Discovered);
    }

    #[test]
    fn test_info_not_found() {
        let reg = PluginRegistry::new();
        assert!(reg.info("missing").is_none());
    }

    #[test]
    fn test_list_plugins() {
        let mut reg = PluginRegistry::new();
        reg.register(dummy("a"));
        reg.register(dummy("b"));
        let list = reg.list();
        assert_eq!(list.len(), 2);
    }

    #[tokio::test]
    async fn test_active_plugins() {
        let mut reg = PluginRegistry::new();
        reg.register(dummy("a"));
        reg.register(dummy("b"));
        reg.install("a").await.unwrap();
        reg.activate("a").await.unwrap();
        let active = reg.active();
        assert_eq!(active.len(), 1);
        assert!(active.contains(&"a".to_string()));
    }

    #[test]
    fn test_contains_and_len() {
        let mut reg = PluginRegistry::new();
        assert!(!reg.contains("x"));
        reg.register(dummy("x"));
        assert!(reg.contains("x"));
        assert_eq!(reg.len(), 1);
    }

    #[test]
    fn test_default_registry() {
        let reg: PluginRegistry = Default::default();
        assert!(reg.is_empty());
    }
}
