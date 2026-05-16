pub mod awakening;
pub mod config;
pub mod loader;

pub use awakening::{AgentModelEntry, AwakeningProfile};
pub use config::{AgentConfig, AppConfig, ServerConfig, TuiConfig};
pub use loader::ConfigLoader;

use anyhow::Result;
use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Central configuration holder with hot-reload support
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub app: AppConfig,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub tui: TuiConfig,
    #[serde(default)]
    pub agent: AgentConfig,
}

impl Config {
    /// Load configuration from a file path
    pub fn load(path: &str) -> Result<Self> {
        ConfigLoader::load(path)
    }

    /// Load default configuration from standard locations
    pub fn load_default() -> Result<Self> {
        ConfigLoader::load_default()
    }

    /// Wrap in ArcSwap for hot-reload support
    pub fn into_shared(self) -> SharedConfig {
        SharedConfig(Arc::new(ArcSwap::new(Arc::new(self))))
    }
}

/// Thread-safe shared configuration with lock-free reads
#[derive(Clone)]
pub struct SharedConfig(Arc<ArcSwap<Config>>);

impl SharedConfig {
    pub fn load(&self) -> Arc<Config> {
        (*self.0.load()).clone()
    }

    #[allow(dead_code)]
    pub fn store(&self, config: Config) {
        self.0.store(Arc::new(config));
    }
}

impl std::fmt::Debug for SharedConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SharedConfig").field(&self.load()).finish()
    }
}
