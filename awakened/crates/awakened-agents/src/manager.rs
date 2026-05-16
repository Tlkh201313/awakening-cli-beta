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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::AgentState;
    use anyhow::Result;

    #[derive(Debug)]
    struct DummyAgent {
        name: String,
        state: AgentState,
    }

    #[async_trait::async_trait]
    impl Agent for DummyAgent {
        fn name(&self) -> &str {
            &self.name
        }
        fn agent_type(&self) -> &str {
            "dummy"
        }
        async fn spawn(&mut self) -> Result<()> {
            self.state = AgentState::Running;
            Ok(())
        }
        async fn communicate(&mut self, _message: &str) -> Result<String> {
            Ok("pong".to_string())
        }
        async fn terminate(&mut self) -> Result<()> {
            self.state = AgentState::Terminated;
            Ok(())
        }
        fn id(&self) -> Uuid {
            Uuid::new_v4()
        }
        fn state(&self) -> AgentState {
            self.state.clone()
        }
    }

    fn dummy(name: &str) -> Box<dyn Agent> {
        Box::new(DummyAgent {
            name: name.to_string(),
            state: AgentState::Idle,
        })
    }

    fn running_dummy(name: &str) -> Box<dyn Agent> {
        Box::new(DummyAgent {
            name: name.to_string(),
            state: AgentState::Running,
        })
    }

    #[test]
    fn test_new_manager_is_empty() {
        let mgr = AgentManager::new(5);
        assert!(mgr.is_empty());
        assert_eq!(mgr.len(), 0);
    }

    #[test]
    fn test_register_agent() {
        let mut mgr = AgentManager::new(5);
        let _id = mgr.register(dummy("alpha"));
        assert!(!mgr.is_empty());
        assert_eq!(mgr.len(), 1);
    }

    #[test]
    fn test_register_multiple() {
        let mut mgr = AgentManager::new(5);
        let id1 = mgr.register(dummy("a"));
        let id2 = mgr.register(dummy("b"));
        assert_eq!(mgr.len(), 2);
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_info_retrieval() {
        let mut mgr = AgentManager::new(5);
        let id = mgr.register(dummy("test-agent"));
        let info = mgr.info(id).unwrap();
        assert_eq!(info.name, "test-agent");
        assert_eq!(info.agent_type, "dummy");
        assert_eq!(info.state, AgentState::Idle);
    }

    #[test]
    fn test_info_not_found() {
        let mgr = AgentManager::new(5);
        assert!(mgr.info(Uuid::new_v4()).is_none());
    }

    #[test]
    fn test_list_agents() {
        let mut mgr = AgentManager::new(5);
        mgr.register(dummy("a"));
        mgr.register(dummy("b"));
        let list = mgr.list();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_running_agents() {
        let mut mgr = AgentManager::new(5);
        let running_id = mgr.register(running_dummy("r1"));
        let idle_id = mgr.register(dummy("i1"));
        let running = mgr.running();
        assert_eq!(running.len(), 1);
        assert!(running.contains(&running_id));
        assert!(!running.contains(&idle_id));
    }

    #[tokio::test]
    async fn test_spawn_agent() {
        let mut mgr = AgentManager::new(5);
        let id = mgr.register(dummy("spawner"));
        mgr.spawn(id).await.unwrap();
    }

    #[tokio::test]
    async fn test_spawn_not_found() {
        let mut mgr = AgentManager::new(5);
        let err = mgr.spawn(Uuid::new_v4()).await.unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[tokio::test]
    async fn test_spawn_max_concurrent() {
        let mut mgr = AgentManager::new(1);
        let id1 = mgr.register(dummy("a"));
        let id2 = mgr.register(dummy("b"));
        mgr.spawn(id1).await.unwrap();
        let err = mgr.spawn(id2).await.unwrap_err();
        assert!(err.to_string().contains("Maximum concurrent"));
    }

    #[tokio::test]
    async fn test_communicate() {
        let mut mgr = AgentManager::new(5);
        let id = mgr.register(dummy("chatty"));
        let response = mgr.communicate(id, "ping").await.unwrap();
        assert_eq!(response, "pong");
    }

    #[tokio::test]
    async fn test_communicate_not_found() {
        let mut mgr = AgentManager::new(5);
        let err = mgr.communicate(Uuid::new_v4(), "hello").await.unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[tokio::test]
    async fn test_terminate_not_found() {
        let mut mgr = AgentManager::new(5);
        let err = mgr.terminate(Uuid::new_v4()).await.unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[tokio::test]
    async fn test_terminate_all() {
        let mut mgr = AgentManager::new(5);
        mgr.register(dummy("a"));
        mgr.register(dummy("b"));
        mgr.terminate_all().await.unwrap();
    }
}
