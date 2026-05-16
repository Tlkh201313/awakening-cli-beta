use anyhow::{Context, Result};
use std::collections::HashMap;
use uuid::Uuid;

use crate::agent::{AgentError, AgentInfo, AgentState};
use crate::Agent;

/// Manages the lifecycle of sub-agents
pub struct AgentManager {
    agents: HashMap<Uuid, Box<dyn Agent>>,
    max_concurrent: usize,
}

impl AgentManager {
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            agents: HashMap::new(),
            max_concurrent,
        }
    }

    /// Register an agent
    pub fn register(&mut self, agent: Box<dyn Agent>) -> Uuid {
        let id = Uuid::new_v4();
        tracing::info!(
            "Registering agent: {} (type: {})",
            agent.name(),
            agent.agent_type()
        );
        self.agents.insert(id, agent);
        id
    }

    /// Spawn an agent by ID
    pub async fn spawn(&mut self, id: Uuid) -> Result<()> {
        // Check state and count running agents first (immutable borrow)
        let (is_running, running_count) = {
            let agent = self
                .agents
                .get(&id)
                .ok_or_else(|| AgentError::NotFound(id.to_string()))?;

            let is_running = matches!(agent.state(), AgentState::Running | AgentState::Spawning);
            let running_count = self
                .agents
                .values()
                .filter(|a| matches!(a.state(), AgentState::Running))
                .count();
            (is_running, running_count)
        };

        if is_running {
            return Err(AgentError::AlreadyRunning(id.to_string()).into());
        }

        if running_count >= self.max_concurrent {
            return Err(anyhow::anyhow!(
                "Maximum concurrent agents reached: {}",
                self.max_concurrent
            ));
        }

        // Now mutable borrow - proper error handling instead of unwrap()
        let agent = self
            .agents
            .get_mut(&id)
            .ok_or_else(|| AgentError::NotFound(id.to_string()))?;
        tracing::info!("Spawning agent: {}", agent.name());
        agent.spawn().await?;
        Ok(())
    }

    /// Send a message to an agent
    pub async fn communicate(&mut self, id: Uuid, message: &str) -> Result<String> {
        let agent = self
            .agents
            .get_mut(&id)
            .ok_or_else(|| AgentError::NotFound(id.to_string()))?;

        tracing::debug!("Communicating with agent {}: {}", agent.name(), message);
        agent
            .communicate(message)
            .await
            .with_context(|| format!("Communication failed with agent: {}", agent.name()))
    }

    /// Terminate an agent
    pub async fn terminate(&mut self, id: Uuid) -> Result<()> {
        let agent = self
            .agents
            .get_mut(&id)
            .ok_or_else(|| AgentError::NotFound(id.to_string()))?;

        tracing::info!("Terminating agent: {}", agent.name());
        agent.terminate().await?;
        Ok(())
    }

    /// Terminate all running agents
    pub async fn terminate_all(&mut self) -> Result<()> {
        let ids: Vec<Uuid> = self.agents.keys().copied().collect();
        for id in ids {
            if let Err(e) = self.terminate(id).await {
                tracing::warn!("Failed to terminate agent {}: {}", id, e);
            }
        }
        Ok(())
    }

    /// Get agent info
    pub fn info(&self, id: Uuid) -> Option<AgentInfo> {
        self.agents.get(&id).map(|a| {
            let mut info = a.info();
            info.id = id;
            info
        })
    }

    /// List all agents
    pub fn list(&self) -> Vec<(Uuid, AgentInfo)> {
        self.agents
            .iter()
            .map(|(id, agent)| {
                let mut info = agent.info();
                info.id = *id;
                (*id, info)
            })
            .collect()
    }

    /// Get running agents
    pub fn running(&self) -> Vec<Uuid> {
        self.agents
            .iter()
            .filter(|(_, a)| matches!(a.state(), AgentState::Running))
            .map(|(id, _)| *id)
            .collect()
    }

    /// Get agent count
    pub fn len(&self) -> usize {
        self.agents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }
}
