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
