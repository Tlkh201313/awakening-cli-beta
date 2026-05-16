use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::memory::{AutoMemoryEntry, Category};
use crate::store::AutoMemoryStore;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchMemoryInput {
    pub query: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListMemoryInput {
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgetMemoryInput {
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearStaleMemoryInput {
    pub days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntryOutput {
    pub id: Uuid,
    pub content: String,
    pub category: String,
    pub source: String,
    pub importance: f32,
    pub access_count: u32,
}

impl From<&AutoMemoryEntry> for MemoryEntryOutput {
    fn from(entry: &AutoMemoryEntry) -> Self {
        Self {
            id: entry.id,
            content: entry.content.clone(),
            category: entry.category.to_string(),
            source: entry.source.clone(),
            importance: entry.importance,
            access_count: entry.access_count,
        }
    }
}

pub struct SearchMemoryTool;

impl SearchMemoryTool {
    pub fn execute(store: &AutoMemoryStore, input: SearchMemoryInput) -> Vec<MemoryEntryOutput> {
        store
            .search(&input.query)
            .into_iter()
            .map(MemoryEntryOutput::from)
            .collect()
    }
}

pub struct ListMemoryTool;

impl ListMemoryTool {
    pub fn execute(store: &AutoMemoryStore, input: ListMemoryInput) -> Vec<MemoryEntryOutput> {
        match input.category {
            Some(cat_str) => {
                let category = Self::parse_category(&cat_str);
                match category {
                    Some(cat) => store
                        .get_by_category(&cat)
                        .into_iter()
                        .map(MemoryEntryOutput::from)
                        .collect(),
                    None => Vec::new(),
                }
            }
            None => store.entries.iter().map(MemoryEntryOutput::from).collect(),
        }
    }

    fn parse_category(s: &str) -> Option<Category> {
        match s.to_lowercase().as_str() {
            "buildcommand" | "build_command" | "build command" => Some(Category::BuildCommand),
            "debuginsight" | "debug_insight" | "debug insight" => Some(Category::DebugInsight),
            "pattern" => Some(Category::Pattern),
            "preference" => Some(Category::Preference),
            "architecture" => Some(Category::Architecture),
            "errorsolution" | "error_solution" | "error solution" => Some(Category::ErrorSolution),
            _ => None,
        }
    }
}

pub struct ForgetMemoryTool;

impl ForgetMemoryTool {
    pub fn execute(store: &mut AutoMemoryStore, input: ForgetMemoryInput) -> bool {
        let before = store.entries.len();
        store.entries.retain(|e| e.id != input.id);
        store.entries.len() < before
    }
}

pub struct ClearStaleMemoryTool;

impl ClearStaleMemoryTool {
    pub fn execute(store: &mut AutoMemoryStore, input: ClearStaleMemoryInput) -> usize {
        store.prune_stale(input.days)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::AutoMemoryEntry;
    use std::path::PathBuf;

    fn make_store() -> AutoMemoryStore {
        AutoMemoryStore::new(PathBuf::from("/tmp/test"))
    }

    fn add_test_entries(store: &mut AutoMemoryStore) {
        store.add(AutoMemoryEntry::new(
            "cargo build --release".into(),
            Category::BuildCommand,
            "session-1".into(),
            0.8,
        ));
        store.add(AutoMemoryEntry::new(
            "use anyhow for errors".into(),
            Category::Pattern,
            "session-1".into(),
            0.6,
        ));
        store.add(AutoMemoryEntry::new(
            "prefer tokio over async-std".into(),
            Category::Preference,
            "session-2".into(),
            0.7,
        ));
    }

    #[test]
    fn test_search_memory_tool() {
        let mut store = make_store();
        add_test_entries(&mut store);

        let results = SearchMemoryTool::execute(
            &store,
            SearchMemoryInput {
                query: "cargo".into(),
            },
        );
        assert_eq!(results.len(), 1);
        assert!(results[0].content.contains("cargo"));
    }

    #[test]
    fn test_search_memory_tool_no_results() {
        let store = make_store();
        let results = SearchMemoryTool::execute(
            &store,
            SearchMemoryInput {
                query: "nonexistent".into(),
            },
        );
        assert!(results.is_empty());
    }

    #[test]
    fn test_list_memory_tool_all() {
        let mut store = make_store();
        add_test_entries(&mut store);

        let results = ListMemoryTool::execute(&store, ListMemoryInput { category: None });
        assert_eq!(results.len(), 3);
    }

    #[test]
    fn test_list_memory_tool_by_category() {
        let mut store = make_store();
        add_test_entries(&mut store);

        let results = ListMemoryTool::execute(
            &store,
            ListMemoryInput {
                category: Some("BuildCommand".into()),
            },
        );
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].category, "Build Command");
    }

    #[test]
    fn test_list_memory_tool_by_category_snake_case() {
        let mut store = make_store();
        add_test_entries(&mut store);

        let results = ListMemoryTool::execute(
            &store,
            ListMemoryInput {
                category: Some("error_solution".into()),
            },
        );
        assert!(results.is_empty());
    }

    #[test]
    fn test_list_memory_tool_invalid_category() {
        let mut store = make_store();
        add_test_entries(&mut store);

        let results = ListMemoryTool::execute(
            &store,
            ListMemoryInput {
                category: Some("invalid".into()),
            },
        );
        assert!(results.is_empty());
    }

    #[test]
    fn test_forget_memory_tool() {
        let mut store = make_store();
        add_test_entries(&mut store);
        let id = store.entries[0].id;

        let removed = ForgetMemoryTool::execute(&mut store, ForgetMemoryInput { id });
        assert!(removed);
        assert_eq!(store.entries.len(), 2);
    }

    #[test]
    fn test_forget_memory_tool_not_found() {
        let mut store = make_store();
        add_test_entries(&mut store);

        let removed =
            ForgetMemoryTool::execute(&mut store, ForgetMemoryInput { id: Uuid::new_v4() });
        assert!(!removed);
        assert_eq!(store.entries.len(), 3);
    }

    #[test]
    fn test_clear_stale_memory_tool() {
        let mut store = make_store();
        let mut stale = AutoMemoryEntry::new("old".into(), Category::Pattern, "s".into(), 0.5);
        stale.last_accessed = chrono::Utc::now() - chrono::Duration::days(60);
        store.add(stale);
        store.add(AutoMemoryEntry::new(
            "new".into(),
            Category::Pattern,
            "s".into(),
            0.5,
        ));

        let removed = ClearStaleMemoryTool::execute(&mut store, ClearStaleMemoryInput { days: 30 });
        assert_eq!(removed, 1);
        assert_eq!(store.entries.len(), 1);
    }

    #[test]
    fn test_memory_entry_output_conversion() {
        let entry = AutoMemoryEntry::new("test".into(), Category::BuildCommand, "src".into(), 0.9);
        let output = MemoryEntryOutput::from(&entry);
        assert_eq!(output.content, "test");
        assert_eq!(output.category, "Build Command");
        assert_eq!(output.source, "src");
        assert!((output.importance - 0.9).abs() < f32::EPSILON);
    }
}
