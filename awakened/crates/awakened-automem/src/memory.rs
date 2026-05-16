use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Category {
    BuildCommand,
    DebugInsight,
    Pattern,
    Preference,
    Architecture,
    ErrorSolution,
}

impl Category {
    pub fn display_name(&self) -> &'static str {
        match self {
            Category::BuildCommand => "Build Command",
            Category::DebugInsight => "Debug Insight",
            Category::Pattern => "Pattern",
            Category::Preference => "Preference",
            Category::Architecture => "Architecture",
            Category::ErrorSolution => "Error Solution",
        }
    }
}

impl std::fmt::Display for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoMemoryEntry {
    pub id: Uuid,
    pub content: String,
    pub category: Category,
    pub source: String,
    pub importance: f32,
    pub created_at: DateTime<Utc>,
    pub last_accessed: DateTime<Utc>,
    pub access_count: u32,
}

impl AutoMemoryEntry {
    pub fn new(content: String, category: Category, source: String, importance: f32) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            content,
            category,
            source,
            importance: importance.clamp(0.0, 1.0),
            created_at: now,
            last_accessed: now,
            access_count: 0,
        }
    }

    pub fn touch(&mut self) {
        self.last_accessed = Utc::now();
        self.access_count += 1;
    }

    pub fn is_stale(&self, days: u32) -> bool {
        let threshold = chrono::Duration::days(days as i64);
        Utc::now()
            .signed_duration_since(self.last_accessed)
            > threshold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_entry() {
        let entry = AutoMemoryEntry::new(
            "cargo build --release".to_string(),
            Category::BuildCommand,
            "session-123".to_string(),
            0.8,
        );
        assert_eq!(entry.content, "cargo build --release");
        assert_eq!(entry.category, Category::BuildCommand);
        assert_eq!(entry.source, "session-123");
        assert!((entry.importance - 0.8).abs() < f32::EPSILON);
        assert_eq!(entry.access_count, 0);
    }

    #[test]
    fn test_importance_clamped() {
        let high = AutoMemoryEntry::new("x".into(), Category::Pattern, "s".into(), 1.5);
        assert!((high.importance - 1.0).abs() < f32::EPSILON);

        let low = AutoMemoryEntry::new("x".into(), Category::Pattern, "s".into(), -0.5);
        assert!((low.importance - 0.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_touch() {
        let mut entry = AutoMemoryEntry::new("x".into(), Category::Pattern, "s".into(), 0.5);
        let before = entry.last_accessed;
        let before_count = entry.access_count;

        std::thread::sleep(std::time::Duration::from_millis(10));
        entry.touch();

        assert!(entry.last_accessed >= before);
        assert_eq!(entry.access_count, before_count + 1);
    }

    #[test]
    fn test_is_stale() {
        let mut entry = AutoMemoryEntry::new("x".into(), Category::Pattern, "s".into(), 0.5);
        assert!(!entry.is_stale(30));

        entry.last_accessed = Utc::now() - chrono::Duration::days(60);
        assert!(entry.is_stale(30));
        assert!(!entry.is_stale(90));
    }

    #[test]
    fn test_category_display() {
        assert_eq!(Category::BuildCommand.display_name(), "Build Command");
        assert_eq!(Category::DebugInsight.display_name(), "Debug Insight");
        assert_eq!(Category::Pattern.display_name(), "Pattern");
        assert_eq!(Category::Preference.display_name(), "Preference");
        assert_eq!(Category::Architecture.display_name(), "Architecture");
        assert_eq!(Category::ErrorSolution.display_name(), "Error Solution");
    }

    #[test]
    fn test_category_display_trait() {
        assert_eq!(format!("{}", Category::BuildCommand), "Build Command");
    }
}
