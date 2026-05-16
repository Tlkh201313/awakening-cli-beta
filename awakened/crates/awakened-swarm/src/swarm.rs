use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SwarmState {
    Active,
    Paused,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmAgent {
    pub id: Uuid,
    pub name: String,
    pub session_id: String,
    pub state: String,
    pub files_read: HashSet<PathBuf>,
    pub files_edited: HashSet<PathBuf>,
}

impl SwarmAgent {
    pub fn new(id: Uuid, name: String, session_id: String) -> Self {
        tracing::info!(agent_id = %id, name = %name, "Creating new swarm agent");
        Self {
            id,
            name,
            session_id,
            state: "idle".to_string(),
            files_read: HashSet::new(),
            files_edited: HashSet::new(),
        }
    }

    pub fn record_file_read(&mut self, file: PathBuf) {
        tracing::debug!(agent_id = %self.id, file = ?file, "Agent reading file");
        self.files_read.insert(file);
    }

    pub fn record_file_edit(&mut self, file: PathBuf) {
        tracing::debug!(agent_id = %self.id, file = ?file, "Agent editing file");
        self.files_edited.insert(file);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Swarm {
    pub id: String,
    pub repo_path: PathBuf,
    pub agents: std::collections::HashMap<Uuid, SwarmAgent>,
    pub state: SwarmState,
    pub coordinator_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl Swarm {
    pub fn new(id: String, repo_path: PathBuf) -> Self {
        tracing::info!(swarm_id = %id, repo_path = ?repo_path, "Creating new swarm");
        Self {
            id,
            repo_path,
            agents: std::collections::HashMap::new(),
            state: SwarmState::Active,
            coordinator_id: None,
            created_at: chrono::Utc::now(),
        }
    }

    pub fn add_agent(&mut self, agent: SwarmAgent) {
        tracing::info!(swarm_id = %self.id, agent_id = %agent.id, "Adding agent to swarm");
        self.agents.insert(agent.id, agent);
    }

    pub fn remove_agent(&mut self, agent_id: Uuid) -> crate::SwarmResult<()> {
        if self.agents.remove(&agent_id).is_some() {
            tracing::info!(swarm_id = %self.id, agent_id = %agent_id, "Removing agent from swarm");
            if self.coordinator_id == Some(agent_id) {
                self.coordinator_id = None;
                tracing::warn!(swarm_id = %self.id, "Coordinator removed, clearing coordinator");
            }
            Ok(())
        } else {
            Err(crate::SwarmError::AgentNotFound(agent_id.to_string()))
        }
    }

    pub fn set_coordinator(&mut self, agent_id: Uuid) -> crate::SwarmResult<()> {
        if self.agents.contains_key(&agent_id) {
            tracing::info!(swarm_id = %self.id, agent_id = %agent_id, "Setting swarm coordinator");
            self.coordinator_id = Some(agent_id);
            Ok(())
        } else {
            Err(crate::SwarmError::AgentNotFound(agent_id.to_string()))
        }
    }

    pub fn get_files_read_by(&self, agent_id: Uuid) -> Option<&HashSet<PathBuf>> {
        self.agents.get(&agent_id).map(|a| &a.files_read)
    }

    pub fn get_files_edited_by(&self, agent_id: Uuid) -> Option<&HashSet<PathBuf>> {
        self.agents.get(&agent_id).map(|a| &a.files_edited)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_agent(id: &str) -> SwarmAgent {
        SwarmAgent {
            id: Uuid::parse_str(id).unwrap(),
            name: format!("agent-{}", id),
            session_id: format!("session-{}", id),
            state: "active".to_string(),
            files_read: HashSet::new(),
            files_edited: HashSet::new(),
        }
    }

    #[test]
    fn test_swarm_creation() {
        let swarm = Swarm::new("test-swarm".to_string(), PathBuf::from("/tmp/test"));
        assert_eq!(swarm.id, "test-swarm");
        assert_eq!(swarm.agents.len(), 0);
        assert!(swarm.coordinator_id.is_none());
        assert!(matches!(swarm.state, SwarmState::Active));
    }

    #[test]
    fn test_add_agent() {
        let mut swarm = Swarm::new("test".to_string(), PathBuf::from("/tmp"));
        let agent = test_agent("00000000-0000-0000-0000-000000000001");
        swarm.add_agent(agent);
        assert_eq!(swarm.agents.len(), 1);
    }

    #[test]
    fn test_remove_agent() {
        let mut swarm = Swarm::new("test".to_string(), PathBuf::from("/tmp"));
        let id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        swarm.add_agent(test_agent("00000000-0000-0000-0000-000000000001"));
        swarm.remove_agent(id).unwrap();
        assert_eq!(swarm.agents.len(), 0);
    }

    #[test]
    fn test_remove_nonexistent_agent() {
        let mut swarm = Swarm::new("test".to_string(), PathBuf::from("/tmp"));
        let id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        assert!(swarm.remove_agent(id).is_err());
    }

    #[test]
    fn test_remove_coordinator_clears_coordinator() {
        let mut swarm = Swarm::new("test".to_string(), PathBuf::from("/tmp"));
        let id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        swarm.add_agent(test_agent("00000000-0000-0000-0000-000000000001"));
        swarm.set_coordinator(id).unwrap();
        swarm.remove_agent(id).unwrap();
        assert!(swarm.coordinator_id.is_none());
    }

    #[test]
    fn test_set_coordinator() {
        let mut swarm = Swarm::new("test".to_string(), PathBuf::from("/tmp"));
        let id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        swarm.add_agent(test_agent("00000000-0000-0000-0000-000000000001"));
        swarm.set_coordinator(id).unwrap();
        assert_eq!(swarm.coordinator_id, Some(id));
    }

    #[test]
    fn test_set_coordinator_nonexistent() {
        let mut swarm = Swarm::new("test".to_string(), PathBuf::from("/tmp"));
        let id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        assert!(swarm.set_coordinator(id).is_err());
    }

    #[test]
    fn test_agent_file_tracking() {
        let mut agent = test_agent("00000000-0000-0000-0000-000000000001");
        agent.record_file_read(PathBuf::from("src/main.rs"));
        agent.record_file_edit(PathBuf::from("src/lib.rs"));
        assert_eq!(agent.files_read.len(), 1);
        assert_eq!(agent.files_edited.len(), 1);
    }

    #[test]
    fn test_get_files_read_by() {
        let mut swarm = Swarm::new("test".to_string(), PathBuf::from("/tmp"));
        let id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let mut agent = test_agent("00000000-0000-0000-0000-000000000001");
        agent.record_file_read(PathBuf::from("src/main.rs"));
        swarm.add_agent(agent);
        let files = swarm.get_files_read_by(id).unwrap();
        assert!(files.contains(&PathBuf::from("src/main.rs")));
    }

    #[test]
    fn test_get_files_read_by_nonexistent() {
        let swarm = Swarm::new("test".to_string(), PathBuf::from("/tmp"));
        let id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        assert!(swarm.get_files_read_by(id).is_none());
    }
}
