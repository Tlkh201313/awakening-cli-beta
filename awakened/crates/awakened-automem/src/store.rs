use std::path::PathBuf;

use anyhow::Result;
use tracing::debug;

use crate::memory::{AutoMemoryEntry, Category};

const MAX_ENTRIES: usize = 1000;
const DEFAULT_FILENAME: &str = "automem.json";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AutoMemoryStore {
    pub entries: Vec<AutoMemoryEntry>,
    pub data_dir: PathBuf,
}

impl AutoMemoryStore {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            entries: Vec::new(),
            data_dir,
        }
    }

    pub fn add(&mut self, entry: AutoMemoryEntry) {
        if self.entries.len() >= MAX_ENTRIES {
            self.evict_lowest_importance();
        }
        self.entries.push(entry);
    }

    pub fn search(&self, query: &str) -> Vec<&AutoMemoryEntry> {
        let query_lower = query.to_lowercase();
        self.entries
            .iter()
            .filter(|e| {
                e.content.to_lowercase().contains(&query_lower)
                    || e.category.to_string().to_lowercase().contains(&query_lower)
            })
            .collect()
    }

    pub fn get_by_category(&self, category: &Category) -> Vec<&AutoMemoryEntry> {
        self.entries
            .iter()
            .filter(|e| e.category == *category)
            .collect()
    }

    pub fn prune_stale(&mut self, days: u32) -> usize {
        let before = self.entries.len();
        self.entries.retain(|e| !e.is_stale(days));
        let removed = before - self.entries.len();
        if removed > 0 {
            debug!("Pruned {} stale entries ({} days threshold)", removed, days);
        }
        removed
    }

    pub fn save(&self) -> Result<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        let path = self.data_dir.join(DEFAULT_FILENAME);
        let json = serde_json::to_string_pretty(&self.entries)?;
        std::fs::write(&path, json)?;
        debug!("Saved {} entries to {:?}", self.entries.len(), path);
        Ok(())
    }

    pub fn load(data_dir: PathBuf) -> Result<Self> {
        let path = data_dir.join(DEFAULT_FILENAME);
        if !path.exists() {
            debug!("No existing store found at {:?}, creating empty", path);
            return Ok(Self::new(data_dir));
        }

        let json = std::fs::read_to_string(&path)?;
        let entries: Vec<AutoMemoryEntry> = serde_json::from_str(&json)?;
        debug!("Loaded {} entries from {:?}", entries.len(), path);
        Ok(Self { entries, data_dir })
    }

    fn evict_lowest_importance(&mut self) {
        if let Some(min_idx) = self
            .entries
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.importance
                    .partial_cmp(&b.importance)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(idx, _)| idx)
        {
            let removed = self.entries.remove(min_idx);
            debug!(
                "Evicted lowest importance entry ({}): {:?}",
                removed.importance,
                removed.content.chars().take(50).collect::<String>()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Category;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("automem_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_entry(content: &str, category: Category, importance: f32) -> AutoMemoryEntry {
        AutoMemoryEntry::new(content.into(), category, "test".into(), importance)
    }

    #[test]
    fn test_add_entry() {
        let dir = temp_dir();
        let mut store = AutoMemoryStore::new(dir);
        let entry = make_entry("cargo build", Category::BuildCommand, 0.8);
        store.add(entry);
        assert_eq!(store.entries.len(), 1);
    }

    #[test]
    fn test_search_by_content() {
        let dir = temp_dir();
        let mut store = AutoMemoryStore::new(dir);
        store.add(make_entry(
            "cargo build --release",
            Category::BuildCommand,
            0.8,
        ));
        store.add(make_entry("use anyhow for errors", Category::Pattern, 0.6));

        let results = store.search("cargo");
        assert_eq!(results.len(), 1);
        assert!(results[0].content.contains("cargo"));
    }

    #[test]
    fn test_search_by_category() {
        let dir = temp_dir();
        let mut store = AutoMemoryStore::new(dir);
        store.add(make_entry("cargo build", Category::BuildCommand, 0.8));
        store.add(make_entry("npm test", Category::BuildCommand, 0.5));
        store.add(make_entry("prefer anyhow", Category::Preference, 0.7));

        let results = store.search("build command");
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_get_by_category() {
        let dir = temp_dir();
        let mut store = AutoMemoryStore::new(dir);
        store.add(make_entry("cargo build", Category::BuildCommand, 0.8));
        store.add(make_entry("npm test", Category::BuildCommand, 0.5));
        store.add(make_entry("prefer anyhow", Category::Preference, 0.7));

        let build = store.get_by_category(&Category::BuildCommand);
        assert_eq!(build.len(), 2);

        let pref = store.get_by_category(&Category::Preference);
        assert_eq!(pref.len(), 1);
    }

    #[test]
    fn test_prune_stale() {
        let dir = temp_dir();
        let mut store = AutoMemoryStore::new(dir);
        let fresh = make_entry("fresh", Category::Pattern, 0.5);
        let mut stale = make_entry("stale", Category::Pattern, 0.5);
        stale.last_accessed = chrono::Utc::now() - chrono::Duration::days(60);

        store.add(fresh);
        store.add(stale);
        assert_eq!(store.entries.len(), 2);

        let removed = store.prune_stale(30);
        assert_eq!(removed, 1);
        assert_eq!(store.entries.len(), 1);
        assert_eq!(store.entries[0].content, "fresh");
    }

    #[test]
    fn test_eviction_on_full() {
        let dir = temp_dir();
        let mut store = AutoMemoryStore::new(dir);

        for i in 0..MAX_ENTRIES {
            store.add(make_entry(
                &format!("entry {}", i),
                Category::Pattern,
                (i as f32) / (MAX_ENTRIES as f32),
            ));
        }
        assert_eq!(store.entries.len(), MAX_ENTRIES);

        store.add(make_entry("new high", Category::Pattern, 1.0));
        assert_eq!(store.entries.len(), MAX_ENTRIES);
        assert!(store.entries.iter().any(|e| e.content == "new high"));
        assert!(!store.entries.iter().any(|e| e.content == "entry 0"));
    }

    #[test]
    fn test_save_and_load() {
        let dir = temp_dir();
        let mut store = AutoMemoryStore::new(dir.clone());
        store.add(make_entry("cargo build", Category::BuildCommand, 0.8));
        store.add(make_entry("use anyhow", Category::Pattern, 0.6));
        store.save().unwrap();

        let loaded = AutoMemoryStore::load(dir).unwrap();
        assert_eq!(loaded.entries.len(), 2);
        assert!(loaded.entries.iter().any(|e| e.content == "cargo build"));
    }

    #[test]
    fn test_load_empty_when_missing() {
        let dir = temp_dir();
        let store = AutoMemoryStore::load(dir).unwrap();
        assert_eq!(store.entries.len(), 0);
    }

    #[test]
    fn test_serialization_roundtrip() {
        let entry = make_entry("test content", Category::ErrorSolution, 0.9);
        let json = serde_json::to_string(&entry).unwrap();
        let decoded: AutoMemoryEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.content, entry.content);
        assert_eq!(decoded.category, entry.category);
        assert!((decoded.importance - entry.importance).abs() < f32::EPSILON);
    }
}
