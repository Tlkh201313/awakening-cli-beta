use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

use crate::checkpoint::Checkpoint;
use crate::error::CheckpointError;

const MAX_CHECKPOINTS_PER_SESSION: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointSummary {
    pub id: Uuid,
    pub session_id: Uuid,
    pub label: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub file_count: usize,
}

#[derive(Debug, Clone)]
pub struct CheckpointStore {
    pub data_dir: PathBuf,
}

impl CheckpointStore {
    pub fn new(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        Ok(Self {
            data_dir: data_dir.to_path_buf(),
        })
    }

    pub fn save(&self, checkpoint: &Checkpoint) -> Result<()> {
        let path = self.checkpoint_path(&checkpoint.id);

        let json = serde_json::to_string_pretty(checkpoint)?;
        std::fs::write(&path, json)?;

        self.auto_cleanup(&checkpoint.session_id)?;

        tracing::info!(
            checkpoint_id = %checkpoint.id,
            session_id = %checkpoint.session_id,
            "checkpoint saved"
        );

        Ok(())
    }

    pub fn load(&self, session_id: &Uuid) -> Result<Vec<Checkpoint>> {
        let mut checkpoints = Vec::new();

        if !self.data_dir.exists() {
            return Ok(checkpoints);
        }

        for entry in std::fs::read_dir(&self.data_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }

            let content = std::fs::read_to_string(&path)?;
            let checkpoint: Checkpoint = serde_json::from_str(&content)?;

            if &checkpoint.session_id == session_id {
                checkpoints.push(checkpoint);
            }
        }

        checkpoints.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(checkpoints)
    }

    pub fn get(&self, id: &Uuid) -> Result<Checkpoint> {
        let path = self.checkpoint_path(id);

        if !path.exists() {
            return Err(CheckpointError::NotFound(format!(
                "Checkpoint {} not found",
                id
            ))
            .into());
        }

        let content = std::fs::read_to_string(&path)?;
        let checkpoint: Checkpoint = serde_json::from_str(&content)?;
        Ok(checkpoint)
    }

    pub fn delete(&self, id: &Uuid) -> Result<()> {
        let path = self.checkpoint_path(id);

        if !path.exists() {
            return Err(CheckpointError::NotFound(format!(
                "Checkpoint {} not found",
                id
            ))
            .into());
        }

        std::fs::remove_file(&path)?;

        tracing::info!(checkpoint_id = %id, "checkpoint deleted");
        Ok(())
    }

    pub fn list(&self, session_id: &Uuid) -> Result<Vec<CheckpointSummary>> {
        let checkpoints = self.load(session_id)?;

        Ok(checkpoints
            .iter()
            .map(|cp| CheckpointSummary {
                id: cp.id,
                session_id: cp.session_id,
                label: cp.label.clone(),
                created_at: cp.created_at,
                file_count: cp.files.len(),
            })
            .collect())
    }

    fn checkpoint_path(&self, id: &Uuid) -> PathBuf {
        self.data_dir.join(format!("{}.json", id))
    }

    fn auto_cleanup(&self, session_id: &Uuid) -> Result<()> {
        let mut checkpoints = self.load(session_id)?;

        if checkpoints.len() > MAX_CHECKPOINTS_PER_SESSION {
            checkpoints.sort_by(|a, b| a.created_at.cmp(&b.created_at));

            let to_remove = checkpoints.len() - MAX_CHECKPOINTS_PER_SESSION;

            for cp in checkpoints.iter().take(to_remove) {
                let path = self.checkpoint_path(&cp.id);
                if path.exists() {
                    std::fs::remove_file(&path)?;
                    tracing::debug!(checkpoint_id = %cp.id, "auto-cleanup removed old checkpoint");
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkpoint::Checkpoint;
    use std::collections::HashMap;

    fn make_checkpoint(session_id: Uuid, label: &str) -> Checkpoint {
        Checkpoint {
            id: Uuid::new_v4(),
            session_id,
            label: label.to_string(),
            created_at: chrono::Utc::now(),
            files: HashMap::new(),
        }
    }

    #[test]
    fn test_store_save_and_load() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = CheckpointStore::new(temp_dir.path()).unwrap();
        let session_id = Uuid::new_v4();

        let cp1 = make_checkpoint(session_id, "first");
        let cp2 = make_checkpoint(session_id, "second");

        store.save(&cp1).unwrap();
        store.save(&cp2).unwrap();

        let loaded = store.load(&session_id).unwrap();
        assert_eq!(loaded.len(), 2);

        let labels: Vec<&str> = loaded.iter().map(|c| c.label.as_str()).collect();
        assert!(labels.contains(&"first"));
        assert!(labels.contains(&"second"));
    }

    #[test]
    fn test_store_get() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = CheckpointStore::new(temp_dir.path()).unwrap();
        let session_id = Uuid::new_v4();

        let cp = make_checkpoint(session_id, "test");
        let id = cp.id;
        store.save(&cp).unwrap();

        let retrieved = store.get(&id).unwrap();
        assert_eq!(retrieved.id, id);
        assert_eq!(retrieved.label, "test");
    }

    #[test]
    fn test_store_delete() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = CheckpointStore::new(temp_dir.path()).unwrap();
        let session_id = Uuid::new_v4();

        let cp = make_checkpoint(session_id, "to-delete");
        let id = cp.id;
        store.save(&cp).unwrap();

        store.delete(&id).unwrap();

        let result = store.get(&id);
        assert!(result.is_err());

        let loaded = store.load(&session_id).unwrap();
        assert!(loaded.is_empty());
    }

    #[test]
    fn test_store_list() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = CheckpointStore::new(temp_dir.path()).unwrap();
        let session_id = Uuid::new_v4();

        let cp1 = make_checkpoint(session_id, "one");
        let cp2 = make_checkpoint(session_id, "two");
        store.save(&cp1).unwrap();
        store.save(&cp2).unwrap();

        let summaries = store.list(&session_id).unwrap();
        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[0].file_count, 0);
    }

    #[test]
    fn test_store_auto_cleanup_at_20() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = CheckpointStore::new(temp_dir.path()).unwrap();
        let session_id = Uuid::new_v4();

        // Save 25 checkpoints
        for i in 0..25 {
            let mut cp = make_checkpoint(session_id, &format!("cp-{}", i));
            // Stagger creation times so cleanup removes oldest
            cp.created_at = chrono::Utc::now() + chrono::Duration::seconds(i);
            store.save(&cp).unwrap();
        }

        let loaded = store.load(&session_id).unwrap();
        assert_eq!(loaded.len(), MAX_CHECKPOINTS_PER_SESSION);

        // Verify oldest were removed (kept the 20 newest)
        let labels: Vec<&str> = loaded.iter().map(|c| c.label.as_str()).collect();
        for label in &labels {
            let num: i64 = label.strip_prefix("cp-").unwrap().parse().unwrap();
            assert!(num >= 5, "Should have removed checkpoints 0-4");
        }
    }

    #[test]
    fn test_store_isolates_sessions() {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = CheckpointStore::new(temp_dir.path()).unwrap();
        let session_a = Uuid::new_v4();
        let session_b = Uuid::new_v4();

        store.save(&make_checkpoint(session_a, "a-1")).unwrap();
        store.save(&make_checkpoint(session_b, "b-1")).unwrap();

        let a_list = store.list(&session_a).unwrap();
        let b_list = store.list(&session_b).unwrap();

        assert_eq!(a_list.len(), 1);
        assert_eq!(b_list.len(), 1);
        assert_eq!(a_list[0].label, "a-1");
        assert_eq!(b_list[0].label, "b-1");
    }
}
