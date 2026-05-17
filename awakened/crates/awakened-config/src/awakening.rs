//! Optional `~/.awakening.json` profile (OpenClaude-style agent routing / models).

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Per-model/provider entry (OpenClaude `agentModels` shape).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentModelEntry {
    pub base_url: String,
    pub api_key: String,
}

/// User-level Awakening profile for routing and multi-provider setups.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AwakeningProfile {
    #[serde(default, rename = "agentModels")]
    pub agent_models: HashMap<String, AgentModelEntry>,
    #[serde(default, rename = "agentRouting")]
    pub agent_routing: HashMap<String, String>,
    #[serde(default, rename = "defaultProvider")]
    pub default_provider: Option<String>,
}

impl AwakeningProfile {
    /// Load `~/.awakening.json` if present; otherwise empty profile.
    pub fn load_default() -> Result<Self> {
        let path = awakening_path();
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read {:?}", path))?;
        let profile: Self = serde_json::from_str(&raw)
            .with_context(|| format!("Invalid JSON in {:?}", path))?;
        Ok(profile)
    }

    /// Write profile to `~/.awakening.json` (pretty JSON).
    pub fn save_default(&self) -> Result<()> {
        let path = awakening_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create {:?}", parent))?;
        }
        let raw = serde_json::to_string_pretty(self)
            .with_context(|| "Failed to serialize awakening profile")?;
        fs::write(&path, raw).with_context(|| format!("Failed to write {:?}", path))?;
        Ok(())
    }

    pub fn default_path() -> PathBuf {
        awakening_path()
    }
}

fn awakening_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".awakening.json")
}
