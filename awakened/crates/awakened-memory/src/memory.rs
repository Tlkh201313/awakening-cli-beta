use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use uuid::Uuid;

/// Types of memory entries
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum MemoryType {
    /// Short-term working memory
    ShortTerm,
    /// Long-term persistent memory
    LongTerm,
    /// Session-specific memory
    Session,
    /// Learned patterns and preferences
    Learned,
}

/// A single memory entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: Uuid,
    pub memory_type: MemoryType,
    pub content: String,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub importance: f32,
}

impl MemoryEntry {
    pub fn new(memory_type: MemoryType, content: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            memory_type,
            content,
            metadata: serde_json::json!({}),
            created_at: now,
            updated_at: now,
            importance: 0.5,
        }
    }

    pub fn with_importance(mut self, importance: f32) -> Self {
        self.importance = importance.clamp(0.0, 1.0);
        self
    }

    pub fn with_metadata(mut self, metadata: serde_json::Value) -> Self {
        self.metadata = metadata;
        self
    }
}

/// Memory system interface
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub entries: Vec<MemoryEntry>,
    pub max_entries: usize,
}

impl Memory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries,
        }
    }

    pub fn add(&mut self, entry: MemoryEntry) {
        if self.entries.len() >= self.max_entries {
            // Remove lowest importance entry
            if let Some(min_idx) = self
                .entries
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.importance
                        .partial_cmp(&b.importance)
                        .unwrap_or(Ordering::Equal)
                })
                .map(|(idx, _)| idx)
            {
                self.entries.remove(min_idx);
            }
        }
        self.entries.push(entry);
    }

    pub fn get(&self, id: Uuid) -> Option<&MemoryEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn remove(&mut self, id: Uuid) -> Option<MemoryEntry> {
        if let Some(idx) = self.entries.iter().position(|e| e.id == id) {
            Some(self.entries.remove(idx))
        } else {
            None
        }
    }

    pub fn search(&self, query: &str) -> Vec<&MemoryEntry> {
        self.entries
            .iter()
            .filter(|e| e.content.to_lowercase().contains(&query.to_lowercase()))
            .collect()
    }

    pub fn by_type(&self, memory_type: &MemoryType) -> Vec<&MemoryEntry> {
        self.entries
            .iter()
            .filter(|e| &e.memory_type == memory_type)
            .collect()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_memory_entry_creation() {
        let entry = MemoryEntry::new(MemoryType::ShortTerm, "test content".to_string());
        assert_eq!(entry.content, "test content");
        assert_eq!(entry.importance, 0.5);
        assert!(entry.id != Uuid::nil());
    }

    #[test]
    fn test_memory_entry_with_importance() {
        let entry =
            MemoryEntry::new(MemoryType::LongTerm, "important".to_string()).with_importance(0.9);
        assert_eq!(entry.importance, 0.9);
    }

    #[test]
    fn test_memory_entry_importance_clamped() {
        let entry = MemoryEntry::new(MemoryType::LongTerm, "test".to_string()).with_importance(5.0);
        assert_eq!(entry.importance, 1.0);

        let entry =
            MemoryEntry::new(MemoryType::LongTerm, "test".to_string()).with_importance(-1.0);
        assert_eq!(entry.importance, 0.0);
    }

    #[test]
    fn test_memory_add_and_len() {
        let mut memory = Memory::new(10);
        assert!(memory.is_empty());

        memory.add(MemoryEntry::new(
            MemoryType::ShortTerm,
            "entry1".to_string(),
        ));
        memory.add(MemoryEntry::new(
            MemoryType::ShortTerm,
            "entry2".to_string(),
        ));
        assert_eq!(memory.len(), 2);
    }

    #[test]
    fn test_memory_evicts_lowest_importance() {
        let mut memory = Memory::new(2);
        memory.add(MemoryEntry::new(MemoryType::ShortTerm, "low".to_string()).with_importance(0.1));
        memory
            .add(MemoryEntry::new(MemoryType::ShortTerm, "high".to_string()).with_importance(0.9));
        // Adding third should evict "low"
        memory.add(
            MemoryEntry::new(MemoryType::ShortTerm, "medium".to_string()).with_importance(0.5),
        );
        assert_eq!(memory.len(), 2);
        assert!(memory.entries.iter().any(|e| e.content == "high"));
        assert!(memory.entries.iter().any(|e| e.content == "medium"));
        assert!(!memory.entries.iter().any(|e| e.content == "low"));
    }

    #[test]
    fn test_memory_search() {
        let mut memory = Memory::new(10);
        memory.add(MemoryEntry::new(
            MemoryType::ShortTerm,
            "hello world".to_string(),
        ));
        memory.add(MemoryEntry::new(
            MemoryType::ShortTerm,
            "goodbye world".to_string(),
        ));
        memory.add(MemoryEntry::new(
            MemoryType::ShortTerm,
            "foo bar".to_string(),
        ));

        let results = memory.search("world");
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_memory_search_case_insensitive() {
        let mut memory = Memory::new(10);
        memory.add(MemoryEntry::new(
            MemoryType::ShortTerm,
            "Hello World".to_string(),
        ));
        let results = memory.search("hello");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_memory_by_type() {
        let mut memory = Memory::new(10);
        memory.add(MemoryEntry::new(MemoryType::ShortTerm, "short".to_string()));
        memory.add(MemoryEntry::new(MemoryType::LongTerm, "long".to_string()));
        memory.add(MemoryEntry::new(
            MemoryType::ShortTerm,
            "short2".to_string(),
        ));

        let short = memory.by_type(&MemoryType::ShortTerm);
        assert_eq!(short.len(), 2);
    }

    #[test]
    fn test_memory_remove() {
        let mut memory = Memory::new(10);
        let entry = MemoryEntry::new(MemoryType::ShortTerm, "remove me".to_string());
        let id = entry.id;
        memory.add(entry);
        assert!(memory.get(id).is_some());

        let removed = memory.remove(id);
        assert!(removed.is_some());
        assert!(memory.get(id).is_none());
    }

    #[test]
    fn test_memory_remove_nonexistent() {
        let mut memory = Memory::new(10);
        let result = memory.remove(Uuid::nil());
        assert!(result.is_none());
    }

    #[test]
    fn test_memory_clear() {
        let mut memory = Memory::new(10);
        memory.add(MemoryEntry::new(MemoryType::ShortTerm, "entry".to_string()));
        memory.clear();
        assert!(memory.is_empty());
    }

    #[test]
    fn test_memory_serialization() {
        let mut memory = Memory::new(10);
        memory.add(MemoryEntry::new(MemoryType::ShortTerm, "test".to_string()));
        let json = serde_json::to_string(&memory).unwrap();
        let loaded: Memory = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.len(), 1);
    }
}
