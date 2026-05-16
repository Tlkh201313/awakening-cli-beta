use regex::Regex;
use tracing::debug;

use crate::memory::{AutoMemoryEntry, Category};

pub struct MemoryExtractor;

impl MemoryExtractor {
    pub fn new() -> Self {
        Self
    }

    pub fn extract_from_turn(&self, prompt: &str, response: &str) -> Vec<AutoMemoryEntry> {
        let mut entries = Vec::new();

        entries.extend(self.extract_build_commands(prompt));
        entries.extend(self.extract_build_commands(response));
        entries.extend(self.extract_error_solutions(prompt, response));
        entries.extend(self.extract_patterns(prompt));
        entries.extend(self.extract_patterns(response));
        entries.extend(self.extract_preferences(prompt));

        debug!("Extracted {} memory entries from turn", entries.len());
        entries
    }

    pub fn extract_from_tool_result(&self, tool_name: &str, result: &str) -> Vec<AutoMemoryEntry> {
        let mut entries = Vec::new();

        match tool_name {
            name if name.contains("bash") || name.contains("shell") => {
                entries.extend(self.extract_build_commands(result));
                entries.extend(self.extract_error_solutions("", result));
            }
            name if name.contains("test") => {
                entries.extend(self.extract_test_patterns(result));
            }
            name if name.contains("read") || name.contains("file") => {
                entries.extend(self.extract_architecture_insights(result));
            }
            _ => {}
        }

        debug!(
            "Extracted {} entries from tool result: {}",
            entries.len(),
            tool_name
        );
        entries
    }

    fn extract_build_commands(&self, text: &str) -> Vec<AutoMemoryEntry> {
        let mut entries = Vec::new();

        let patterns = [
            (
                Regex::new(r"(cargo\s+\S+)").unwrap(),
                Category::BuildCommand,
                0.7,
            ),
            (
                Regex::new(r"(npm\s+\S+)").unwrap(),
                Category::BuildCommand,
                0.6,
            ),
            (
                Regex::new(r"(make\s+\S+)").unwrap(),
                Category::BuildCommand,
                0.6,
            ),
            (
                Regex::new(r"(python\s+\S+)").unwrap(),
                Category::BuildCommand,
                0.5,
            ),
            (
                Regex::new(r"(go\s+\S+)").unwrap(),
                Category::BuildCommand,
                0.5,
            ),
        ];

        for (re, category, importance) in &patterns {
            for cap in re.captures_iter(text) {
                if let Some(cmd) = cap.get(1) {
                    let cmd_str = cmd.as_str().trim();
                    if cmd_str.len() > 5 && cmd_str.len() < 200 {
                        entries.push(AutoMemoryEntry::new(
                            cmd_str.to_string(),
                            category.clone(),
                            "extractor".to_string(),
                            *importance,
                        ));
                    }
                }
            }
        }

        entries
    }

    fn extract_error_solutions(&self, prompt: &str, response: &str) -> Vec<AutoMemoryEntry> {
        let mut entries = Vec::new();

        let error_patterns = [
            Regex::new(r"(?i)(error|failed|panic|exception)[^.\n]*[.:]\s*([^\n]{10,200})").unwrap(),
            Regex::new(r"(?i)(cannot|unable to|does not exist|not found)[^.\n]{5,200}").unwrap(),
            Regex::new(r"E\d{4}[^.\n]{5,200}").unwrap(),
        ];

        for re in &error_patterns {
            for cap in re.captures_iter(response) {
                let full = cap.get(0).map(|m| m.as_str().trim()).unwrap_or("");
                if full.len() > 10 && full.len() < 300 {
                    entries.push(AutoMemoryEntry::new(
                        full.to_string(),
                        Category::ErrorSolution,
                        "extractor".to_string(),
                        0.8,
                    ));
                }
            }
        }

        if !prompt.is_empty() {
            for re in &error_patterns {
                for cap in re.captures_iter(prompt) {
                    let full = cap.get(0).map(|m| m.as_str().trim()).unwrap_or("");
                    if full.len() > 10 && full.len() < 300 {
                        entries.push(AutoMemoryEntry::new(
                            full.to_string(),
                            Category::ErrorSolution,
                            "extractor".to_string(),
                            0.6,
                        ));
                    }
                }
            }
        }

        entries
    }

    fn extract_patterns(&self, text: &str) -> Vec<AutoMemoryEntry> {
        let mut entries = Vec::new();

        let pattern_indicators = [
            Regex::new(r"(?i)(best practice|pattern|convention|idiomatic|recommended approach)[^.\n]{10,300}").unwrap(),
            Regex::new(r"(?i)(always|never|avoid|prefer|should)\s+(use|create|add|set|configure)[^.\n]{10,200}").unwrap(),
        ];

        for re in &pattern_indicators {
            for cap in re.captures_iter(text) {
                let full = cap.get(0).map(|m| m.as_str().trim()).unwrap_or("");
                if full.len() > 15 && full.len() < 400 {
                    entries.push(AutoMemoryEntry::new(
                        full.to_string(),
                        Category::Pattern,
                        "extractor".to_string(),
                        0.6,
                    ));
                }
            }
        }

        entries
    }

    fn extract_preferences(&self, text: &str) -> Vec<AutoMemoryEntry> {
        let mut entries = Vec::new();

        let pref_patterns = [
            Regex::new(r"(?i)(I prefer|I like|I want|don't use|avoid using|use [a-zA-Z]+ instead)[^.\n]{10,200}").unwrap(),
            Regex::new(r"(?i)(keep it|make it|set it to)[^.\n]{10,150}").unwrap(),
        ];

        for re in &pref_patterns {
            for cap in re.captures_iter(text) {
                let full = cap.get(0).map(|m| m.as_str().trim()).unwrap_or("");
                if full.len() > 10 && full.len() < 300 {
                    entries.push(AutoMemoryEntry::new(
                        full.to_string(),
                        Category::Preference,
                        "extractor".to_string(),
                        0.7,
                    ));
                }
            }
        }

        entries
    }

    fn extract_test_patterns(&self, text: &str) -> Vec<AutoMemoryEntry> {
        let mut entries = Vec::new();

        if text.contains("passed") || text.contains("ok") {
            entries.push(AutoMemoryEntry::new(
                "Tests passed successfully".to_string(),
                Category::DebugInsight,
                "extractor".to_string(),
                0.3,
            ));
        }

        if text.contains("failed") || text.contains("FAILED") {
            let failure_re = Regex::new(r"(?i)(test\s+\S+\s+failed|FAILED)[^.\n]{0,200}").unwrap();
            for cap in failure_re.captures_iter(text) {
                let full = cap.get(0).map(|m| m.as_str().trim()).unwrap_or("");
                if !full.is_empty() {
                    entries.push(AutoMemoryEntry::new(
                        full.to_string(),
                        Category::ErrorSolution,
                        "extractor".to_string(),
                        0.7,
                    ));
                }
            }
        }

        entries
    }

    fn extract_architecture_insights(&self, text: &str) -> Vec<AutoMemoryEntry> {
        let mut entries = Vec::new();

        let arch_patterns = [
            Regex::new(r"(?i)(struct|enum|trait|interface|class)\s+\w+[^;]{10,200}").unwrap(),
            Regex::new(r"(?i)(module|package|crate)\s+\w+[^;]{10,150}").unwrap(),
        ];

        for re in &arch_patterns {
            for cap in re.captures_iter(text) {
                let full = cap.get(0).map(|m| m.as_str().trim()).unwrap_or("");
                if full.len() > 15 && full.len() < 300 {
                    entries.push(AutoMemoryEntry::new(
                        full.to_string(),
                        Category::Architecture,
                        "extractor".to_string(),
                        0.5,
                    ));
                }
            }
        }

        entries
    }
}

impl Default for MemoryExtractor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_build_command_cargo() {
        let extractor = MemoryExtractor::new();
        let entries = extractor
            .extract_build_commands("Running: cargo build --release --features full\nDone");
        assert!(!entries.is_empty());
        assert!(entries.iter().any(|e| e.category == Category::BuildCommand));
        assert!(entries.iter().any(|e| e.content.contains("cargo build")));
    }

    #[test]
    fn test_extract_build_command_npm() {
        let extractor = MemoryExtractor::new();
        let entries = extractor.extract_build_commands("$ npm run build -- --prod");
        assert!(!entries.is_empty());
        assert!(entries.iter().any(|e| e.content.contains("npm")));
    }

    #[test]
    fn test_extract_error_solution() {
        let extractor = MemoryExtractor::new();
        let response =
            "Error: cannot find module 'foo' in scope. Add it to Cargo.toml dependencies.";
        let entries = extractor.extract_error_solutions("", response);
        assert!(!entries.is_empty());
        assert!(entries
            .iter()
            .any(|e| e.category == Category::ErrorSolution));
    }

    #[test]
    fn test_extract_error_code_pattern() {
        let extractor = MemoryExtractor::new();
        let response = "error[E0382]: borrow of moved value: `x`";
        let entries = extractor.extract_error_solutions("", response);
        assert!(!entries.is_empty());
    }

    #[test]
    fn test_extract_patterns() {
        let extractor = MemoryExtractor::new();
        let text = "Best practice: always use Result for error handling instead of unwrap";
        let entries = extractor.extract_patterns(text);
        assert!(!entries.is_empty());
        assert!(entries.iter().any(|e| e.category == Category::Pattern));
    }

    #[test]
    fn test_extract_preferences() {
        let extractor = MemoryExtractor::new();
        let text = "I prefer using anyhow for application-level error handling";
        let entries = extractor.extract_preferences(text);
        assert!(!entries.is_empty());
        assert!(entries.iter().any(|e| e.category == Category::Preference));
    }

    #[test]
    fn test_extract_from_turn_detects_build() {
        let extractor = MemoryExtractor::new();
        let prompt = "How do I build this project?";
        let response = "Run: cargo build --release";
        let entries = extractor.extract_from_turn(prompt, response);
        assert!(entries.iter().any(|e| e.category == Category::BuildCommand));
    }

    #[test]
    fn test_extract_from_tool_result_bash() {
        let extractor = MemoryExtractor::new();
        let result = "cargo test --all\n   Compiling... ok\n   42 passed";
        let entries = extractor.extract_from_tool_result("bash", result);
        assert!(!entries.is_empty());
    }

    #[test]
    fn test_extract_from_tool_result_test_failure() {
        let extractor = MemoryExtractor::new();
        let result = "test test_foo ... FAILED\nassertion failed: left == right";
        let entries = extractor.extract_from_tool_result("test_runner", result);
        assert!(entries
            .iter()
            .any(|e| e.category == Category::ErrorSolution));
    }

    #[test]
    fn test_extract_from_tool_result_unknown() {
        let extractor = MemoryExtractor::new();
        let entries = extractor.extract_from_tool_result("unknown_tool", "some result");
        assert!(entries.is_empty());
    }

    #[test]
    fn test_no_extraction_on_short_strings() {
        let extractor = MemoryExtractor::new();
        let entries = extractor.extract_build_commands("cargo");
        assert!(entries.is_empty());
    }
}
