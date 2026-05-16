use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

use crate::checkpoint::Checkpoint;
use crate::store::CheckpointStore;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCheckpointInput {
    pub label: String,
    pub session_id: Uuid,
    pub base_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCheckpointOutput {
    pub id: Uuid,
    pub label: String,
    pub file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreCheckpointInput {
    pub id: Uuid,
    pub base_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreCheckpointOutput {
    pub restored_files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListCheckpointsInput {
    pub session_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListCheckpointsOutput {
    pub checkpoints: Vec<crate::store::CheckpointSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteCheckpointInput {
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteCheckpointOutput {
    pub deleted: bool,
}

pub struct CreateCheckpointTool;

impl CreateCheckpointTool {
    pub fn execute(
        store: &CheckpointStore,
        input: CreateCheckpointInput,
    ) -> Result<CreateCheckpointOutput> {
        tracing::info!(
            label = %input.label,
            session_id = %input.session_id,
            base_dir = %input.base_dir.display(),
            "creating checkpoint"
        );

        let checkpoint = Checkpoint::create(&input.label, input.session_id, &input.base_dir)?;
        let file_count = checkpoint.files.len();
        let id = checkpoint.id;

        store.save(&checkpoint)?;

        Ok(CreateCheckpointOutput {
            id,
            label: input.label,
            file_count,
        })
    }
}

pub struct RestoreCheckpointTool;

impl RestoreCheckpointTool {
    pub fn execute(
        store: &CheckpointStore,
        input: RestoreCheckpointInput,
    ) -> Result<RestoreCheckpointOutput> {
        tracing::info!(
            checkpoint_id = %input.id,
            base_dir = %input.base_dir.display(),
            "restoring checkpoint"
        );

        let checkpoint = store.get(&input.id)?;
        let restored_files = checkpoint.restore(&input.base_dir)?;

        Ok(RestoreCheckpointOutput { restored_files })
    }
}

pub struct ListCheckpointsTool;

impl ListCheckpointsTool {
    pub fn execute(
        store: &CheckpointStore,
        input: ListCheckpointsInput,
    ) -> Result<ListCheckpointsOutput> {
        tracing::info!(session_id = %input.session_id, "listing checkpoints");

        let checkpoints = store.list(&input.session_id)?;

        Ok(ListCheckpointsOutput { checkpoints })
    }
}

pub struct DeleteCheckpointTool;

impl DeleteCheckpointTool {
    pub fn execute(
        store: &CheckpointStore,
        input: DeleteCheckpointInput,
    ) -> Result<DeleteCheckpointOutput> {
        tracing::info!(checkpoint_id = %input.id, "deleting checkpoint");

        store.delete(&input.id)?;

        Ok(DeleteCheckpointOutput { deleted: true })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setup_temp_workspace() -> (PathBuf, tempfile::TempDir) {
        let temp_dir = tempfile::tempdir().unwrap();
        let base = temp_dir.path().to_path_buf();
        fs::write(base.join("test.txt"), "hello").unwrap();
        (base, temp_dir)
    }

    fn setup_store() -> (CheckpointStore, tempfile::TempDir) {
        let temp_dir = tempfile::tempdir().unwrap();
        let store = CheckpointStore::new(temp_dir.path()).unwrap();
        (store, temp_dir)
    }

    #[test]
    fn test_create_checkpoint_tool() {
        let (base, _workspace) = setup_temp_workspace();
        let (store, _store_dir) = setup_store();
        let session_id = Uuid::new_v4();

        let output = CreateCheckpointTool::execute(
            &store,
            CreateCheckpointInput {
                label: "test-checkpoint".to_string(),
                session_id,
                base_dir: base.clone(),
            },
        )
        .unwrap();

        assert_eq!(output.label, "test-checkpoint");
        assert_eq!(output.file_count, 1);

        // Verify it was saved
        let loaded = store.load(&session_id).unwrap();
        assert_eq!(loaded.len(), 1);
    }

    #[test]
    fn test_restore_checkpoint_tool() {
        let (base, _workspace) = setup_temp_workspace();
        let (store, _store_dir) = setup_store();
        let session_id = Uuid::new_v4();

        // Create and save
        let create_output = CreateCheckpointTool::execute(
            &store,
            CreateCheckpointInput {
                label: "restore-test".to_string(),
                session_id,
                base_dir: base.clone(),
            },
        )
        .unwrap();

        // Modify the file
        fs::write(base.join("test.txt"), "modified").unwrap();

        // Restore
        let restore_output = RestoreCheckpointTool::execute(
            &store,
            RestoreCheckpointInput {
                id: create_output.id,
                base_dir: base.clone(),
            },
        )
        .unwrap();

        assert_eq!(restore_output.restored_files.len(), 1);
        assert_eq!(fs::read_to_string(base.join("test.txt")).unwrap(), "hello");
    }

    #[test]
    fn test_list_checkpoints_tool() {
        let (base, _workspace) = setup_temp_workspace();
        let (store, _store_dir) = setup_store();
        let session_id = Uuid::new_v4();

        CreateCheckpointTool::execute(
            &store,
            CreateCheckpointInput {
                label: "first".to_string(),
                session_id,
                base_dir: base.clone(),
            },
        )
        .unwrap();

        CreateCheckpointTool::execute(
            &store,
            CreateCheckpointInput {
                label: "second".to_string(),
                session_id,
                base_dir: base.clone(),
            },
        )
        .unwrap();

        let output =
            ListCheckpointsTool::execute(&store, ListCheckpointsInput { session_id }).unwrap();

        assert_eq!(output.checkpoints.len(), 2);
    }

    #[test]
    fn test_delete_checkpoint_tool() {
        let (base, _workspace) = setup_temp_workspace();
        let (store, _store_dir) = setup_store();
        let session_id = Uuid::new_v4();

        let create_output = CreateCheckpointTool::execute(
            &store,
            CreateCheckpointInput {
                label: "delete-me".to_string(),
                session_id,
                base_dir: base.clone(),
            },
        )
        .unwrap();

        let delete_output = DeleteCheckpointTool::execute(
            &store,
            DeleteCheckpointInput {
                id: create_output.id,
            },
        )
        .unwrap();

        assert!(delete_output.deleted);

        let list = store.list(&session_id).unwrap();
        assert!(list.is_empty());
    }
}
