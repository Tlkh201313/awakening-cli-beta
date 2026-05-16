use anyhow::{Context, Result};
use std::path::PathBuf;

use crate::Config;

/// Configuration loader with fallback chain
pub struct ConfigLoader;

impl ConfigLoader {
    /// Load configuration from a specific path
    pub fn load(path: &str) -> Result<Config> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path))?;

        let config: Config = toml::from_str(&content)
            .with_context(|| format!("Failed to parse config file: {}", path))?;

        tracing::info!("Loaded configuration from: {}", path);
        Ok(config)
    }

    /// Load default configuration from standard locations
    /// Searches in order: current dir, home dir, system config
    pub fn load_default() -> Result<Config> {
        let paths = Self::search_paths();

        for path in &paths {
            if path.exists() {
                tracing::debug!("Found config at: {:?}", path);
                return Self::load(&path.to_string_lossy());
            }
        }

        tracing::info!("No config file found, using defaults");
        Ok(Config::default())
    }

    /// Get the list of paths to search for configuration
    fn search_paths() -> Vec<PathBuf> {
        let mut paths = Vec::new();

        // Current directory
        if let Ok(cwd) = std::env::current_dir() {
            paths.push(cwd.join("awakened.toml"));
            paths.push(cwd.join(".awakened.toml"));
        }

        // Home directory
        if let Some(home) = dirs::home_dir() {
            paths.push(home.join(".config").join("awakened").join("config.toml"));
            paths.push(home.join(".awakened.toml"));
        }

        // System config
        if let Some(config_dir) = dirs::config_dir() {
            paths.push(config_dir.join("awakened").join("config.toml"));
        }

        paths
    }

    /// Get the default data directory
    pub fn data_dir() -> Result<PathBuf> {
        let dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from(".awakened"))
            .join("awakened");

        std::fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create data directory: {:?}", dir))?;

        Ok(dir)
    }

    /// Get the default config directory
    pub fn config_dir() -> Result<PathBuf> {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("awakened");

        std::fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create config directory: {:?}", dir))?;

        Ok(dir)
    }
}
