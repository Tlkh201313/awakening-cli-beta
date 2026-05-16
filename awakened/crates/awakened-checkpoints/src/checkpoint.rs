use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

use crate::error::CheckpointError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum FileDiffStatus {
    Created,
    Modified,
    Deleted,
}

impl std::fmt::Display for FileDiffStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileDiffStatus::Created => write!(f, "created"),
            FileDiffStatus::Modified => write!(f, "modified"),
            FileDiffStatus::Deleted => write!(f, "deleted"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileDiff {
    pub path: PathBuf,
    pub old_hash: Option<String>,
    pub new_hash: Option<String>,
    pub status: FileDiffStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSnapshot {
    pub path: PathBuf,
    pub content: String,
    pub hash: String,
    pub size: u64,
}

impl FileSnapshot {
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let hash = compute_hash(content.as_bytes());
        let size = content.len() as u64;
        Ok(Self {
            path: path.to_path_buf(),
            content,
            hash,
            size,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub id: Uuid,
    pub session_id: Uuid,
    pub label: String,
    pub created_at: DateTime<Utc>,
    pub files: HashMap<PathBuf, FileSnapshot>,
}

impl Checkpoint {
    pub fn create(label: &str, session_id: Uuid, base_dir: &Path) -> Result<Self> {
        let mut files = HashMap::new();
        scan_directory(base_dir, &mut files)?;

        Ok(Self {
            id: Uuid::new_v4(),
            session_id,
            label: label.to_string(),
            created_at: Utc::now(),
            files,
        })
    }

    pub fn restore(&self, base_dir: &Path) -> Result<Vec<PathBuf>> {
        let mut restored = Vec::new();

        for (relative_path, snapshot) in &self.files {
            let full_path = base_dir.join(relative_path);

            if let Some(parent) = full_path.parent() {
                std::fs::create_dir_all(parent)?;
            }

            std::fs::write(&full_path, &snapshot.content)?;
            restored.push(full_path);
        }

        tracing::info!(
            checkpoint_id = %self.id,
            restored_count = restored.len(),
            "checkpoint restored"
        );

        Ok(restored)
    }

    pub fn diff(&self, other: &Checkpoint) -> Vec<FileDiff> {
        let mut diffs = Vec::new();

        let all_paths: Vec<&PathBuf> = self
            .files
            .keys()
            .chain(other.files.keys())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        for path in all_paths {
            let old = self.files.get(path);
            let new = other.files.get(path);

            match (old, new) {
                (None, Some(new_snapshot)) => diffs.push(FileDiff {
                    path: path.clone(),
                    old_hash: None,
                    new_hash: Some(new_snapshot.hash.clone()),
                    status: FileDiffStatus::Created,
                }),
                (Some(old_snapshot), None) => diffs.push(FileDiff {
                    path: path.clone(),
                    old_hash: Some(old_snapshot.hash.clone()),
                    new_hash: None,
                    status: FileDiffStatus::Deleted,
                }),
                (Some(old_snapshot), Some(new_snapshot)) => {
                    if old_snapshot.hash != new_snapshot.hash {
                        diffs.push(FileDiff {
                            path: path.clone(),
                            old_hash: Some(old_snapshot.hash.clone()),
                            new_hash: Some(new_snapshot.hash.clone()),
                            status: FileDiffStatus::Modified,
                        });
                    }
                }
                (None, None) => {}
            }
        }

        diffs.sort_by(|a, b| a.path.cmp(&b.path));
        diffs
    }
}

fn compute_hash(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

fn scan_directory(dir: &Path, files: &mut HashMap<PathBuf, FileSnapshot>) -> Result<()> {
    if !dir.exists() {
        return Err(CheckpointError::DirectoryNotFound(format!(
            "Directory not found: {}",
            dir.display()
        ))
        .into());
    }

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if file_name == ".git" || file_name == "target" || file_name == "node_modules" {
                continue;
            }
            scan_directory(&path, files)?;
        } else if path.is_file() {
            if let Ok(snapshot) = FileSnapshot::from_file(&path) {
                if let Ok(relative) = path.strip_prefix(dir) {
                    files.insert(relative.to_path_buf(), snapshot);
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setup_temp_dir() -> (PathBuf, tempfile::TempDir) {
        let temp_dir = tempfile::tempdir().unwrap();
        let base = temp_dir.path().to_path_buf();

        fs::write(base.join("file1.txt"), "hello world").unwrap();
        fs::write(base.join("file2.txt"), "foo bar").unwrap();
        fs::create_dir_all(base.join("subdir")).unwrap();
        fs::write(base.join("subdir/nested.txt"), "nested content").unwrap();

        (base, temp_dir)
    }

    #[test]
    fn test_checkpoint_create() {
        let (base, _temp) = setup_temp_dir();
        let session_id = Uuid::new_v4();
        let checkpoint = Checkpoint::create("test", session_id, &base).unwrap();

        assert_eq!(checkpoint.label, "test");
        assert_eq!(checkpoint.session_id, session_id);
        assert!(checkpoint.files.contains_key(Path::new("file1.txt")));
        assert!(checkpoint.files.contains_key(Path::new("file2.txt")));
        assert!(checkpoint
            .files
            .iter()
            .any(|(k, _)| k.to_string_lossy().contains("nested.txt")));
    }

    #[test]
    fn test_checkpoint_restore_roundtrip() {
        let (base, _temp) = setup_temp_dir();
        let session_id = Uuid::new_v4();
        let checkpoint = Checkpoint::create("initial", session_id, &base).unwrap();

        // Modify files
        fs::write(base.join("file1.txt"), "modified content").unwrap();
        fs::remove_file(base.join("file2.txt")).unwrap();

        // Restore
        let restored = checkpoint.restore(&base).unwrap();
        assert!(restored.len() >= 2);

        // Verify content restored
        assert_eq!(
            fs::read_to_string(base.join("file1.txt")).unwrap(),
            "hello world"
        );
        assert!(base.join("file2.txt").exists());
        assert!(base.join("subdir").join("nested.txt").exists());
        assert_eq!(
            fs::read_to_string(base.join("subdir").join("nested.txt")).unwrap(),
            "nested content"
        );
    }

    #[test]
    fn test_checkpoint_diff_detection() {
        let (base1, _temp1) = setup_temp_dir();
        let (base2, _temp2) = setup_temp_dir();

        // Modify base2
        fs::write(base2.join("file1.txt"), "modified").unwrap();
        fs::remove_file(base2.join("file2.txt")).unwrap();
        fs::write(base2.join("file3.txt"), "new file").unwrap();

        let session_id = Uuid::new_v4();
        let cp1 = Checkpoint::create("before", session_id, &base1).unwrap();
        let cp2 = Checkpoint::create("after", session_id, &base2).unwrap();

        let diffs = cp1.diff(&cp2);

        let modified = diffs
            .iter()
            .find(|d| d.path.to_string_lossy().contains("file1.txt"))
            .unwrap();
        assert!(matches!(modified.status, FileDiffStatus::Modified));

        let deleted = diffs
            .iter()
            .find(|d| d.path.to_string_lossy().contains("file2.txt"))
            .unwrap();
        assert!(matches!(deleted.status, FileDiffStatus::Deleted));

        let created = diffs
            .iter()
            .find(|d| d.path.to_string_lossy().contains("file3.txt"))
            .unwrap();
        assert!(matches!(created.status, FileDiffStatus::Created));
    }

    #[test]
    fn test_file_snapshot_hash() {
        let content = "test content";
        let hash1 = compute_hash(content.as_bytes());
        let hash2 = compute_hash(content.as_bytes());
        assert_eq!(hash1, hash2);

        let hash3 = compute_hash(b"different content");
        assert_ne!(hash1, hash3);
    }
}
