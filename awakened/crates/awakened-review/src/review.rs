use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ReviewType {
    General,
    Security,
    Performance,
    Style,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

impl Severity {
    pub fn weight(&self) -> f32 {
        match self {
            Severity::Critical => 1.0,
            Severity::High => 0.8,
            Severity::Medium => 0.5,
            Severity::Low => 0.3,
            Severity::Info => 0.1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    pub category: String,
    pub file: String,
    pub line: Option<usize>,
    pub message: String,
    pub suggestion: Option<String>,
}

impl Finding {
    pub fn new(
        severity: Severity,
        category: impl Into<String>,
        file: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            category: category.into(),
            file: file.into(),
            line: None,
            message: message.into(),
            suggestion: None,
        }
    }

    pub fn with_line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeReview {
    pub id: Uuid,
    pub target: String,
    pub review_type: ReviewType,
    pub findings: Vec<Finding>,
    pub summary: String,
    pub score: f32,
}

impl CodeReview {
    pub fn new(target: impl Into<String>, review_type: ReviewType) -> Self {
        Self {
            id: Uuid::new_v4(),
            target: target.into(),
            review_type,
            findings: Vec::new(),
            summary: String::new(),
            score: 10.0,
        }
    }

    pub fn add_finding(&mut self, finding: Finding) {
        self.findings.push(finding);
        self.score = self.calculate_score();
    }

    pub fn calculate_score(&self) -> f32 {
        if self.findings.is_empty() {
            return 10.0;
        }

        let penalty: f32 = self
            .findings
            .iter()
            .map(|f| f.severity.weight())
            .sum();

        let score = 10.0 - penalty;
        score.max(0.0).min(10.0)
    }

    pub fn get_by_severity(&self, severity: &Severity) -> Vec<&Finding> {
        self.findings
            .iter()
            .filter(|f| f.severity == *severity)
            .collect()
    }

    pub fn set_summary(&mut self, summary: impl Into<String>) {
        self.summary = summary.into();
    }

    pub fn critical_count(&self) -> usize {
        self.get_by_severity(&Severity::Critical).len()
    }

    pub fn high_count(&self) -> usize {
        self.get_by_severity(&Severity::High).len()
    }

    pub fn has_critical(&self) -> bool {
        self.critical_count() > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_review_starts_perfect_score() {
        let review = CodeReview::new("src/main.rs", ReviewType::General);
        assert_eq!(review.score, 10.0);
        assert!(review.findings.is_empty());
    }

    #[test]
    fn test_add_finding_reduces_score() {
        let mut review = CodeReview::new("src/main.rs", ReviewType::Security);
        let finding = Finding::new(
            Severity::High,
            "security",
            "src/main.rs",
            "Hardcoded API key detected",
        );
        review.add_finding(finding);
        assert!(review.score < 10.0);
        assert_eq!(review.findings.len(), 1);
    }

    #[test]
    fn test_score_bounded_zero_to_ten() {
        let mut review = CodeReview::new("src/main.rs", ReviewType::Security);
        for _ in 0..20 {
            review.add_finding(Finding::new(
                Severity::Critical,
                "security",
                "src/main.rs",
                "Critical issue",
            ));
        }
        assert!(review.score >= 0.0);
        assert!(review.score <= 10.0);
    }

    #[test]
    fn test_get_by_severity() {
        let mut review = CodeReview::new("src/main.rs", ReviewType::General);
        review.add_finding(Finding::new(
            Severity::High,
            "perf",
            "src/a.rs",
            "High issue",
        ));
        review.add_finding(Finding::new(
            Severity::Low,
            "style",
            "src/b.rs",
            "Low issue",
        ));
        review.add_finding(Finding::new(
            Severity::High,
            "security",
            "src/c.rs",
            "Another high",
        ));

        let highs = review.get_by_severity(&Severity::High);
        assert_eq!(highs.len(), 2);
    }

    #[test]
    fn test_severity_weights() {
        assert_eq!(Severity::Critical.weight(), 1.0);
        assert_eq!(Severity::High.weight(), 0.8);
        assert_eq!(Severity::Medium.weight(), 0.5);
        assert_eq!(Severity::Low.weight(), 0.3);
        assert_eq!(Severity::Info.weight(), 0.1);
    }

    #[test]
    fn test_finding_builder() {
        let finding = Finding::new(Severity::Medium, "category", "file.rs", "msg")
            .with_line(42)
            .with_suggestion("Fix it");
        assert_eq!(finding.line, Some(42));
        assert_eq!(finding.suggestion, Some("Fix it".into()));
    }

    #[test]
    fn test_has_critical() {
        let mut review = CodeReview::new("src/main.rs", ReviewType::Security);
        assert!(!review.has_critical());
        review.add_finding(Finding::new(
            Severity::Critical,
            "security",
            "src/main.rs",
            "Critical",
        ));
        assert!(review.has_critical());
    }

    #[test]
    fn test_score_calculation_multiple_findings() {
        let mut review = CodeReview::new("src/main.rs", ReviewType::General);
        review.add_finding(Finding::new(Severity::Medium, "a", "f.rs", "m1"));
        review.add_finding(Finding::new(Severity::Low, "b", "f.rs", "m2"));
        // 10.0 - 0.5 - 0.3 = 9.2
        assert!((review.score - 9.2).abs() < 0.01);
    }
}
