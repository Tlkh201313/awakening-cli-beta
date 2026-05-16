use crate::agent::{AgentState, SubAgent};
use crate::context::SubAgentContext;
use crate::error::SubAgentError;
use crate::roles::AgentRole;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::info;
use uuid::Uuid;

/// Manages the lifecycle of subagents
pub struct SubAgentSpawner {
    agents: Arc<RwLock<HashMap<Uuid, SubAgent>>>,
    max_concurrent: usize,
}

impl SubAgentSpawner {
    pub fn new() -> Self {
        Self::with_max_concurrent(10)
    }

    pub fn with_max_concurrent(max: usize) -> Self {
        Self {
            agents: Arc::new(RwLock::new(HashMap::new())),
            max_concurrent: max,
        }
    }

    /// Spawn a new subagent with the given configuration
    pub async fn spawn(
        &self,
        name: String,
        role: AgentRole,
        context: SubAgentContext,
        allowed_tools: Option<HashSet<String>>,
        max_turns: usize,
    ) -> Result<Uuid, SubAgentError> {
        let agents = self.agents.read().await;
        let running_count = agents
            .values()
            .filter(|a| a.state == AgentState::Running)
            .count();

        if running_count >= self.max_concurrent {
            return Err(SubAgentError::MaxAgentsExceeded(self.max_concurrent));
        }
        drop(agents);

        let (allowed, disallowed) = allowed_tools
            .map(|t| (t, HashSet::new()))
            .unwrap_or_else(|| role.default_tools());

        let mut agent = SubAgent::new(name, role, context, allowed, disallowed, max_turns);
        agent.record_turn();

        let id = agent.id;
        info!(agent_id = %id, name = %agent.name, role = %role, "Spawned subagent");

        let mut agents = self.agents.write().await;
        agents.insert(id, agent);

        Ok(id)
    }

    /// Get a reference to a subagent by ID
    pub async fn get(&self, id: Uuid) -> Option<SubAgent> {
        let agents = self.agents.read().await;
        agents.get(&id).cloned()
    }

    /// Get a mutable reference to a subagent by ID
    pub async fn get_mut(&self, id: Uuid) -> Option<SubAgent> {
        let agents = self.agents.read().await;
        agents.get(&id).cloned()
    }

    /// List all subagents
    pub async fn list(&self) -> Vec<SubAgent> {
        let agents = self.agents.read().await;
        agents.values().cloned().collect()
    }

    /// List subagents filtered by state
    pub async fn list_by_state(&self, state: AgentState) -> Vec<SubAgent> {
        let agents = self.agents.read().await;
        agents
            .values()
            .filter(|a| a.state == state)
            .cloned()
            .collect()
    }

    /// Terminate a subagent by ID
    pub async fn terminate(&self, id: Uuid) -> Result<(), SubAgentError> {
        let mut agents = self.agents.write().await;
        let agent = agents
            .get_mut(&id)
            .ok_or_else(|| SubAgentError::AgentNotFound(id.to_string()))?;

        if agent.state == AgentState::Completed || agent.state == AgentState::Crashed {
            return Err(SubAgentError::InvalidState(format!(
                "Cannot terminate agent in state {}",
                agent.state
            )));
        }

        info!(agent_id = %id, "Terminated subagent");
        agent.complete("Terminated by user".to_string());
        Ok(())
    }

    /// Send a message to a running subagent
    pub async fn send_message(
        &self,
        id: Uuid,
        message: String,
    ) -> Result<(), SubAgentError> {
        let mut agents = self.agents.write().await;
        let agent = agents
            .get_mut(&id)
            .ok_or_else(|| SubAgentError::AgentNotFound(id.to_string()))?;

        if !agent.is_running() {
            return Err(SubAgentError::InvalidState(format!(
                "Cannot send message to agent in state {}",
                agent.state
            )));
        }

        agent.context.add_message(
            crate::context::MessageRole::User,
            message,
        );
        Ok(())
    }

    /// Get the result of a completed subagent
    pub async fn get_result(&self, id: Uuid) -> Option<String> {
        let agents = self.agents.read().await;
        agents.get(&id).and_then(|a| a.result.clone())
    }

    /// Get the number of currently running agents
    pub async fn running_count(&self) -> usize {
        let agents = self.agents.read().await;
        agents
            .values()
            .filter(|a| a.state == AgentState::Running)
            .count()
    }

    /// Get the maximum concurrent agent limit
    pub fn max_concurrent(&self) -> usize {
        self.max_concurrent
    }

    /// Update a subagent's state (used internally by execution loop)
    pub async fn update_state(&self, id: Uuid, state: AgentState) -> Result<(), SubAgentError> {
        let mut agents = self.agents.write().await;
        let agent = agents
            .get_mut(&id)
            .ok_or_else(|| SubAgentError::AgentNotFound(id.to_string()))?;
        agent.state = state;
        Ok(())
    }

    /// Complete a subagent with a result
    pub async fn complete_agent(&self, id: Uuid, result: String) -> Result<(), SubAgentError> {
        let mut agents = self.agents.write().await;
        let agent = agents
            .get_mut(&id)
            .ok_or_else(|| SubAgentError::AgentNotFound(id.to_string()))?;
        agent.complete(result);
        Ok(())
    }

    /// Crash a subagent with an error
    pub async fn crash_agent(&self, id: Uuid, error: String) -> Result<(), SubAgentError> {
        let mut agents = self.agents.write().await;
        let agent = agents
            .get_mut(&id)
            .ok_or_else(|| SubAgentError::AgentNotFound(id.to_string()))?;
        agent.crash(error);
        Ok(())
    }
}

impl Default for SubAgentSpawner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_context() -> SubAgentContext {
        SubAgentContext::new("test system".to_string())
    }

    #[tokio::test]
    async fn test_spawn_returns_id() {
        let spawner = SubAgentSpawner::new();
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        assert!(spawner.get(id).await.is_some());
    }

    #[tokio::test]
    async fn test_spawn_sets_running_state() {
        let spawner = SubAgentSpawner::new();
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        let agent = spawner.get(id).await.unwrap();
        assert_eq!(agent.state, AgentState::Running);
        assert_eq!(agent.current_turn, 1);
    }

    #[tokio::test]
    async fn test_list_returns_all_agents() {
        let spawner = SubAgentSpawner::new();
        spawner
            .spawn(
                "a1".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner
            .spawn(
                "a2".to_string(),
                AgentRole::Executor,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        let list = spawner.list().await;
        assert_eq!(list.len(), 2);
    }

    #[tokio::test]
    async fn test_list_by_state() {
        let spawner = SubAgentSpawner::new();
        let id1 = spawner
            .spawn(
                "a1".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner
            .spawn(
                "a2".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner.terminate(id1).await.unwrap();

        let completed = spawner.list_by_state(AgentState::Completed).await;
        assert_eq!(completed.len(), 1);
        let running = spawner.list_by_state(AgentState::Running).await;
        assert_eq!(running.len(), 1);
    }

    #[tokio::test]
    async fn test_terminate_changes_state_to_completed() {
        let spawner = SubAgentSpawner::new();
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner.terminate(id).await.unwrap();
        let agent = spawner.get(id).await.unwrap();
        assert_eq!(agent.state, AgentState::Completed);
    }

    #[tokio::test]
    async fn test_terminate_nonexistent_agent() {
        let spawner = SubAgentSpawner::new();
        let result = spawner.terminate(Uuid::nil()).await;
        assert!(matches!(result, Err(SubAgentError::AgentNotFound(_))));
    }

    #[tokio::test]
    async fn test_terminate_already_completed() {
        let spawner = SubAgentSpawner::new();
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner.terminate(id).await.unwrap();
        let result = spawner.terminate(id).await;
        assert!(matches!(result, Err(SubAgentError::InvalidState(_))));
    }

    #[tokio::test]
    async fn test_send_message_to_running_agent() {
        let spawner = SubAgentSpawner::new();
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner
            .send_message(id, "hello".to_string())
            .await
            .unwrap();
        let agent = spawner.get(id).await.unwrap();
        assert_eq!(agent.context.conversation.len(), 1);
    }

    #[tokio::test]
    async fn test_send_message_to_completed_agent_fails() {
        let spawner = SubAgentSpawner::new();
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner.terminate(id).await.unwrap();
        let result = spawner.send_message(id, "hello".to_string()).await;
        assert!(matches!(result, Err(SubAgentError::InvalidState(_))));
    }

    #[tokio::test]
    async fn test_get_result_returns_completion_value() {
        let spawner = SubAgentSpawner::new();
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner
            .complete_agent(id, "done!".to_string())
            .await
            .unwrap();
        let result = spawner.get_result(id).await;
        assert_eq!(result, Some("done!".to_string()));
    }

    #[tokio::test]
    async fn test_max_concurrent_limit() {
        let spawner = SubAgentSpawner::with_max_concurrent(2);
        spawner
            .spawn(
                "a1".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner
            .spawn(
                "a2".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        let result = spawner
            .spawn(
                "a3".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await;
        assert!(matches!(result, Err(SubAgentError::MaxAgentsExceeded(2))));
    }

    #[tokio::test]
    async fn test_max_concurrent_allows_completed_to_free_slot() {
        let spawner = SubAgentSpawner::with_max_concurrent(1);
        let id = spawner
            .spawn(
                "a1".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner.terminate(id).await.unwrap();
        // Now a slot is free (only Running counts)
        let result = spawner
            .spawn(
                "a2".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_running_count() {
        let spawner = SubAgentSpawner::new();
        assert_eq!(spawner.running_count().await, 0);
        let id = spawner
            .spawn(
                "a1".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        assert_eq!(spawner.running_count().await, 1);
        spawner.terminate(id).await.unwrap();
        assert_eq!(spawner.running_count().await, 0);
    }

    #[tokio::test]
    async fn test_crash_agent() {
        let spawner = SubAgentSpawner::new();
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                None,
                5,
            )
            .await
            .unwrap();
        spawner.crash_agent(id, "panic!".to_string()).await.unwrap();
        let agent = spawner.get(id).await.unwrap();
        assert_eq!(agent.state, AgentState::Crashed);
        assert!(agent.result.as_ref().unwrap().contains("panic!"));
    }

    #[tokio::test]
    async fn test_custom_allowed_tools() {
        let spawner = SubAgentSpawner::new();
        let mut tools = HashSet::new();
        tools.insert("custom_tool".to_string());
        let id = spawner
            .spawn(
                "test".to_string(),
                AgentRole::Reader,
                test_context(),
                Some(tools),
                5,
            )
            .await
            .unwrap();
        let agent = spawner.get(id).await.unwrap();
        assert!(agent.allowed_tools.contains("custom_tool"));
        assert!(agent.disallowed_tools.is_empty());
    }
}
