use crate::swarm::Swarm;
use crate::SwarmResult;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use tracing::{debug, info, warn};
use uuid::Uuid;

#[derive(Debug, Default)]
pub struct FileRegistry {
    pub readers: HashMap<PathBuf, HashSet<Uuid>>,
    pub editors: HashMap<PathBuf, Uuid>,
}

impl FileRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_read(&mut self, file: PathBuf, agent_id: Uuid) {
        debug!(file = ?file, agent_id = %agent_id, "Recording file read");
        self.readers.entry(file).or_default().insert(agent_id);
    }

    pub fn record_edit(&mut self, file: PathBuf, agent_id: Uuid) -> Vec<Uuid> {
        info!(file = ?file, agent_id = %agent_id, "Recording file edit");
        let readers = self.readers.get(&file).cloned().unwrap_or_default();
        self.editors.insert(file.clone(), agent_id);

        let conflict_targets: Vec<Uuid> = readers
            .into_iter()
            .filter(|reader_id| *reader_id != agent_id)
            .collect();

        if !conflict_targets.is_empty() {
            warn!(
                file = ?file,
                editor = %agent_id,
                targets = ?conflict_targets,
                "File conflict detected"
            );
        }

        conflict_targets
    }
}

#[derive(Debug, Default)]
pub struct SwarmRegistry {
    pub swarms: HashMap<String, Swarm>,
    pub file_registry: FileRegistry,
}

impl SwarmRegistry {
    pub fn new() -> Self {
        info!("Creating new swarm registry");
        Self::default()
    }

    pub fn create_swarm(&mut self, id: String, repo_path: PathBuf) -> &Swarm {
        info!(swarm_id = %id, repo_path = ?repo_path, "Creating swarm in registry");
        let swarm = Swarm::new(id.clone(), repo_path);
        self.swarms.insert(id, swarm);
        self.swarms.values().last().unwrap()
    }

    pub fn get_swarm(&self, id: &str) -> Option<&Swarm> {
        self.swarms.get(id)
    }

    pub fn get_swarm_mut(&mut self, id: &str) -> Option<&mut Swarm> {
        self.swarms.get_mut(id)
    }

    pub fn record_file_read(&mut self, swarm_id: &str, agent_id: Uuid, file: PathBuf) {
        debug!(swarm_id = %swarm_id, agent_id = %agent_id, file = ?file, "Recording file read in registry");
        self.file_registry.record_read(file.clone(), agent_id);

        if let Some(swarm) = self.swarms.get_mut(swarm_id) {
            if let Some(agent) = swarm.agents.get_mut(&agent_id) {
                agent.record_file_read(file);
            }
        }
    }

    pub fn record_file_edit(
        &mut self,
        swarm_id: &str,
        agent_id: Uuid,
        file: PathBuf,
    ) -> Vec<Uuid> {
        info!(swarm_id = %swarm_id, agent_id = %agent_id, file = ?file, "Recording file edit in registry");
        let conflict_targets = self.file_registry.record_edit(file.clone(), agent_id);

        if let Some(swarm) = self.swarms.get_mut(swarm_id) {
            if let Some(agent) = swarm.agents.get_mut(&agent_id) {
                agent.record_file_edit(file);
            }
        }

        conflict_targets
    }

    pub fn list_swarms(&self) -> Vec<&Swarm> {
        self.swarms.values().collect()
    }

    pub fn delete_swarm(&mut self, id: &str) -> SwarmResult<()> {
        if self.swarms.remove(id).is_some() {
            info!(swarm_id = %id, "Deleting swarm from registry");
            Ok(())
        } else {
            Err(crate::SwarmError::SwarmNotFound(id.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swarm::SwarmAgent;

    fn test_agent(id: &str) -> SwarmAgent {
        SwarmAgent {
            id: Uuid::parse_str(id).unwrap(),
            name: format!("agent-{}", id),
            session_id: format!("session-{}", id),
            state: "active".to_string(),
            files_read: std::collections::HashSet::new(),
            files_edited: std::collections::HashSet::new(),
        }
    }

    #[test]
    fn test_create_swarm() {
        let mut registry = SwarmRegistry::new();
        let swarm = registry.create_swarm("test".to_string(), PathBuf::from("/tmp"));
        assert_eq!(swarm.id, "test");
    }

    #[test]
    fn test_get_swarm() {
        let mut registry = SwarmRegistry::new();
        registry.create_swarm("test".to_string(), PathBuf::from("/tmp"));
        assert!(registry.get_swarm("test").is_some());
        assert!(registry.get_swarm("nonexistent").is_none());
    }

    #[test]
    fn test_file_conflict_detection() {
        let mut registry = SwarmRegistry::new();
        registry.create_swarm("test".to_string(), PathBuf::from("/tmp"));

        let agent1 = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let agent2 = Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap();

        let file = PathBuf::from("src/main.rs");

        // Agent 1 reads file
        registry.record_file_read("test", agent1, file.clone());

        // Agent 2 edits file — should notify agent1
        let notified = registry.record_file_edit("test", agent2, file.clone());
        assert!(notified.contains(&agent1));
        assert!(!notified.contains(&agent2));
    }

    #[test]
    fn test_no_conflict_when_same_agent() {
        let mut registry = SwarmRegistry::new();
        registry.create_swarm("test".to_string(), PathBuf::from("/tmp"));

        let agent1 = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let file = PathBuf::from("src/main.rs");

        registry.record_file_read("test", agent1, file.clone());
        let notified = registry.record_file_edit("test", agent1, file.clone());
        assert!(notified.is_empty());
    }

    #[test]
    fn test_delete_swarm() {
        let mut registry = SwarmRegistry::new();
        registry.create_swarm("test".to_string(), PathBuf::from("/tmp"));
        registry.delete_swarm("test").unwrap();
        assert!(registry.get_swarm("test").is_none());
    }

    #[test]
    fn test_delete_nonexistent_swarm() {
        let mut registry = SwarmRegistry::new();
        assert!(registry.delete_swarm("nonexistent").is_err());
    }

    #[test]
    fn test_list_swarms() {
        let mut registry = SwarmRegistry::new();
        registry.create_swarm("a".to_string(), PathBuf::from("/tmp/a"));
        registry.create_swarm("b".to_string(), PathBuf::from("/tmp/b"));
        let swarms = registry.list_swarms();
        assert_eq!(swarms.len(), 2);
    }

    #[test]
    fn test_record_file_read_tracks_on_agent() {
        let mut registry = SwarmRegistry::new();
        registry.create_swarm("test".to_string(), PathBuf::from("/tmp"));

        let agent1 = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let agent = test_agent("00000000-0000-0000-0000-000000000001");
        registry.swarms.get_mut("test").unwrap().add_agent(agent);

        let file = PathBuf::from("src/main.rs");
        registry.record_file_read("test", agent1, file.clone());

        let swarm = registry.get_swarm("test").unwrap();
        let files = swarm.get_files_read_by(agent1).unwrap();
        assert!(files.contains(&file));
    }
}
