use crate::message::CompactMessage;

pub struct Summarizer;

impl Summarizer {
    pub fn new() -> Self {
        Self
    }

    pub fn summarize(&self, messages: &[&CompactMessage]) -> String {
        let mut decisions = Vec::new();
        let mut actions = Vec::new();
        let mut files = Vec::new();
        let mut errors = Vec::new();

        for msg in messages {
            let content = &msg.content;
            let lower = content.to_lowercase();

            if lower.contains("decid") || lower.contains("choose") || lower.contains("use ") {
                decisions.push(content.trim().to_string());
            }

            if lower.contains("modif")
                || lower.contains("edit")
                || lower.contains("creat")
                || lower.contains("add")
                || lower.contains("remov")
                || lower.contains("fix")
                || lower.contains("implement")
                || lower.contains("chang")
                || lower.contains("updat")
            {
                actions.push(content.trim().to_string());
            }

            for word in content.split_whitespace() {
                let cleaned = word.trim_matches(|c: char| {
                    !c.is_alphanumeric() && c != '.' && c != '/' && c != '-' && c != '_'
                });
                if (cleaned.contains('.') || cleaned.contains('/') || cleaned.contains('\\'))
                    && (cleaned.ends_with(".rs")
                        || cleaned.ends_with(".toml")
                        || cleaned.ends_with(".md")
                        || cleaned.ends_with(".json")
                        || cleaned.ends_with(".ts")
                        || cleaned.ends_with(".js")
                        || cleaned.ends_with(".py")
                        || cleaned.ends_with(".txt")
                        || cleaned.ends_with(".yaml")
                        || cleaned.ends_with(".yml"))
                {
                    let path = cleaned.to_string();
                    if !files.contains(&path) {
                        files.push(path);
                    }
                }
            }

            if lower.contains("error")
                || lower.contains("fail")
                || lower.contains("panic")
                || lower.contains("crash")
                || lower.contains("bug")
            {
                errors.push(content.trim().to_string());
            }
        }

        Self::format_summary(&decisions, &actions, &files, &errors)
    }

    pub fn format_summary(
        decisions: &[String],
        actions: &[String],
        files: &[String],
        errors: &[String],
    ) -> String {
        let mut parts = Vec::new();

        parts.push("## Context Summary".to_string());

        if !decisions.is_empty() {
            parts.push(String::from("\n### Decisions"));
            for d in decisions {
                parts.push(format!("- {}", d));
            }
        }

        if !actions.is_empty() {
            parts.push(String::from("\n### Actions Taken"));
            for a in actions {
                parts.push(format!("- {}", a));
            }
        }

        if !files.is_empty() {
            parts.push(String::from("\n### Files Modified"));
            for f in files {
                parts.push(format!("- {}", f));
            }
        }

        if !errors.is_empty() {
            parts.push(String::from("\n### Errors Encountered"));
            for e in errors {
                parts.push(format!("- {}", e));
            }
        }

        if decisions.is_empty() && actions.is_empty() && files.is_empty() && errors.is_empty() {
            parts.push("No significant context to summarize.".to_string());
        }

        parts.join("\n")
    }
}

impl Default for Summarizer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_summarize_extracts_decisions() {
        let summarizer = Summarizer::new();
        let msg = CompactMessage::new("assistant", "I decided to use tokio for async runtime");
        let messages: Vec<&CompactMessage> = vec![&msg];

        let summary = summarizer.summarize(&messages);
        assert!(summary.contains("Decisions"));
    }

    #[test]
    fn test_summarize_extracts_actions() {
        let summarizer = Summarizer::new();
        let msg = CompactMessage::new("assistant", "I modified the config file");
        let messages: Vec<&CompactMessage> = vec![&msg];

        let summary = summarizer.summarize(&messages);
        assert!(summary.contains("Actions Taken"));
    }

    #[test]
    fn test_summarize_extracts_files() {
        let summarizer = Summarizer::new();
        let msg = CompactMessage::new("assistant", "Updated src/main.rs and Cargo.toml");
        let messages: Vec<&CompactMessage> = vec![&msg];

        let summary = summarizer.summarize(&messages);
        assert!(summary.contains("Files Modified"));
        assert!(summary.contains("src/main.rs"));
        assert!(summary.contains("Cargo.toml"));
    }

    #[test]
    fn test_summarize_extracts_errors() {
        let summarizer = Summarizer::new();
        let msg = CompactMessage::new("assistant", "Error: failed to compile the project");
        let messages: Vec<&CompactMessage> = vec![&msg];

        let summary = summarizer.summarize(&messages);
        assert!(summary.contains("Errors Encountered"));
    }

    #[test]
    fn test_summarize_empty_messages() {
        let summarizer = Summarizer::new();
        let messages: Vec<&CompactMessage> = vec![];

        let summary = summarizer.summarize(&messages);
        assert!(summary.contains("Context Summary"));
    }

    #[test]
    fn test_summarize_no_patterns() {
        let summarizer = Summarizer::new();
        let msg = CompactMessage::new("user", "hello there");
        let messages: Vec<&CompactMessage> = vec![&msg];

        let summary = summarizer.summarize(&messages);
        assert!(summary.contains("No significant context"));
    }

    #[test]
    fn test_format_summary_all_sections() {
        let decisions = vec!["Use tokio".to_string()];
        let actions = vec!["Modified main.rs".to_string()];
        let files = vec!["src/main.rs".to_string()];
        let errors = vec!["Compilation error".to_string()];

        let summary = Summarizer::format_summary(&decisions, &actions, &files, &errors);

        assert!(summary.contains("Decisions"));
        assert!(summary.contains("Actions Taken"));
        assert!(summary.contains("Files Modified"));
        assert!(summary.contains("Errors Encountered"));
        assert!(summary.contains("Use tokio"));
        assert!(summary.contains("Modified main.rs"));
        assert!(summary.contains("src/main.rs"));
        assert!(summary.contains("Compilation error"));
    }

    #[test]
    fn test_format_summary_empty_sections() {
        let summary = Summarizer::format_summary(&[], &[], &[], &[]);
        assert!(summary.contains("Context Summary"));
        assert!(summary.contains("No significant context"));
        assert!(!summary.contains("Decisions"));
        assert!(!summary.contains("Actions Taken"));
    }

    #[test]
    fn test_summarize_deduplicates_files() {
        let summarizer = Summarizer::new();
        let msg = CompactMessage::new(
            "assistant",
            "Edited src/main.rs then fixed src/main.rs again",
        );
        let messages: Vec<&CompactMessage> = vec![&msg];

        let summary = summarizer.summarize(&messages);
        // Check the Files Modified section only has one entry for src/main.rs
        let files_section = summary.split("### Files Modified").nth(1);
        if let Some(section) = files_section {
            let count = section.matches("src/main.rs").count();
            assert_eq!(count, 1, "Files section should list src/main.rs only once");
        }
    }
}
