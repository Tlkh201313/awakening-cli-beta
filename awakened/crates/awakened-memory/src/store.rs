use anyhow::{Context, Result};
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::{Memory, MemoryEntry, Session};

/// Persistent memory store backed by JSON files
pub struct MemoryStore {
    data_dir: PathBuf,
    current_session: Option<Uuid>,
}

impl MemoryStore {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            current_session: None,
        }
    }

    /// Initialize the store, creating directories if needed
    pub async fn init(&mut self) -> Result<()> {
        tokio::fs::create_dir_all(&self.data_dir)
            .await
            .with_context(|| format!("Failed to create data directory: {:?}", self.data_dir))?;

        tokio::fs::create_dir_all(self.data_dir.join("sessions")).await?;
        tokio::fs::create_dir_all(self.data_dir.join("memory")).await?;

        tracing::info!("Memory store initialized at: {:?}", self.data_dir);
        Ok(())
    }

    /// Save a session to disk
    pub async fn save_session(&self, session: &Session) -> Result<()> {
        let path = self.session_path(session.id);
        let content = serde_json::to_string_pretty(session)?;
        tokio::fs::write(&path, content)
            .await
            .with_context(|| format!("Failed to save session: {:?}", path))?;
        Ok(())
    }

    /// Load a session from disk
    pub async fn load_session(&self, id: Uuid) -> Result<Session> {
        let path = self.session_path(id);
        let content = tokio::fs::read_to_string(&path)
            .await
            .with_context(|| format!("Failed to load session: {:?}", path))?;
        let session: Session = serde_json::from_str(&content)?;
        Ok(session)
    }

    /// List all sessions
    pub async fn list_sessions(&self) -> Result<Vec<Session>> {
        let dir = self.data_dir.join("sessions");
        let mut sessions = Vec::new();

        let mut entries = tokio::fs::read_dir(&dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let content = tokio::fs::read_to_string(&path).await?;
                match serde_json::from_str::<Session>(&content) {
                    Ok(session) => sessions.push(session),
                    Err(e) => tracing::warn!("Skipping malformed session file {:?}: {}", path, e),
                }
            }
        }

        sessions.sort_by_key(|s| std::cmp::Reverse(s.updated_at));
        Ok(sessions)
    }

    /// Save memory to disk
    pub async fn save_memory(&self, session_id: Uuid, memory: &Memory) -> Result<()> {
        let path = self.memory_path(session_id);
        let content = serde_json::to_string_pretty(memory)?;
        tokio::fs::write(&path, content)
            .await
            .with_context(|| format!("Failed to save memory: {:?}", path))?;
        Ok(())
    }

    /// Load memory from disk
    pub async fn load_memory(&self, session_id: Uuid) -> Result<Memory> {
        let path = self.memory_path(session_id);
        if !path.exists() {
            return Ok(Memory::new(1000));
        }
        let content = tokio::fs::read_to_string(&path)
            .await
            .with_context(|| format!("Failed to load memory: {:?}", path))?;
        let memory: Memory = serde_json::from_str(&content)?;
        Ok(memory)
    }

    /// Append a memory entry
    #[deprecated(since = "0.2.0", note = "Use append_memory_atomic for atomic writes")]
    pub async fn append_memory(&mut self, session_id: Uuid, entry: MemoryEntry) -> Result<()> {
        let mut memory = self.load_memory(session_id).await?;
        memory.add(entry);
        self.save_memory(session_id, &memory).await
    }

    /// Append a memory entry atomically using JSONL format.
    /// Opens the file in append mode and writes one JSON line per entry,
    /// avoiding the read-modify-write race condition of append_memory.
    pub async fn append_memory_atomic(&self, session_id: Uuid, entry: &MemoryEntry) -> Result<()> {
        let jsonl_path = self
            .data_dir
            .join("memory")
            .join(format!("{}.jsonl", session_id));
        let line = serde_json::to_string(entry)?;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&jsonl_path)
            .await
            .with_context(|| format!("Failed to open JSONL file: {:?}", jsonl_path))?;
        file.write_all(line.as_bytes())
            .await
            .with_context(|| format!("Failed to append to JSONL file: {:?}", jsonl_path))?;
        file.write_all(b"\n")
            .await
            .with_context(|| format!("Failed to write newline to JSONL file: {:?}", jsonl_path))?;
        Ok(())
    }

    /// Set the current session
    pub fn set_current_session(&mut self, id: Uuid) {
        self.current_session = Some(id);
    }

    /// Get the current session ID
    pub fn current_session(&self) -> Option<Uuid> {
        self.current_session
    }

    fn session_path(&self, id: Uuid) -> PathBuf {
        self.data_dir.join("sessions").join(format!("{}.json", id))
    }

    fn memory_path(&self, id: Uuid) -> PathBuf {
        self.data_dir.join("memory").join(format!("{}.json", id))
    }
}
