//! Save / restore chat to `~/.local/share/awakened/sessions/` (XDG data dir).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::app::Message;

#[derive(Serialize, Deserialize)]
struct SessionFile {
    messages: Vec<SerMessage>,
}

#[derive(Serialize, Deserialize)]
struct SerMessage {
    role: String,
    content: String,
    is_user: bool,
    timestamp: String,
    streaming: bool,
    tool_call_id: Option<String>,
}

impl From<&Message> for SerMessage {
    fn from(m: &Message) -> Self {
        Self {
            role: m.role.clone(),
            content: m.content.clone(),
            is_user: m.is_user,
            timestamp: m.timestamp.to_rfc3339(),
            streaming: m.streaming,
            tool_call_id: m.tool_call_id.clone(),
        }
    }
}

impl TryFrom<SerMessage> for Message {
    type Error = anyhow::Error;

    fn try_from(m: SerMessage) -> Result<Self> {
        let timestamp = chrono::DateTime::parse_from_rfc3339(&m.timestamp)
            .map(|d| d.with_timezone(&chrono::Utc))
            .with_context(|| format!("bad timestamp in session: {}", m.timestamp))?;
        Ok(Message {
            role: m.role,
            content: m.content,
            is_user: m.is_user,
            timestamp,
            streaming: m.streaming,
            tool_call_id: m.tool_call_id,
        })
    }
}

pub fn sessions_dir() -> Result<PathBuf> {
    let base = dirs::data_local_dir().context("data_local_dir unavailable")?;
    let d = base.join("awakened").join("sessions");
    fs::create_dir_all(&d).with_context(|| format!("mkdir {}", d.display()))?;
    Ok(d)
}

pub fn default_session_path() -> Result<PathBuf> {
    Ok(sessions_dir()?.join("default.json"))
}

pub fn save_default(messages: &[Message]) -> Result<()> {
    let path = default_session_path()?;
    let snap = SessionFile {
        messages: messages.iter().map(SerMessage::from).collect(),
    };
    let json = serde_json::to_string_pretty(&snap).context("serialize session")?;
    fs::write(&path, json).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

pub fn load_default() -> Result<Vec<Message>> {
    let path = default_session_path()?;
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let data = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let snap: SessionFile = serde_json::from_str(&data).context("parse session json")?;
    snap.messages
        .into_iter()
        .map(Message::try_from)
        .collect()
}

pub fn list_saved_sessions() -> Result<Vec<String>> {
    let dir = sessions_dir()?;
    let mut names = Vec::new();
    for ent in fs::read_dir(&dir).with_context(|| format!("read_dir {}", dir.display()))? {
        let ent = ent?;
        let p = ent.path();
        if p.extension().and_then(|s| s.to_str()) == Some("json") {
            names.push(p.file_name().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}
