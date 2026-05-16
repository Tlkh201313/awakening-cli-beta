use serde_json::Value;

use crate::review::{CodeReview, Finding, Severity};

pub struct ReviewReporter;

impl ReviewReporter {
    pub fn format_review(review: &CodeReview) -> String {
        let mut output = String::new();

        output.push_str(&format!("# Code Review Report\n\n"));
        output.push_str(&format!("**ID:** `{}`\n", review.id));
        output.push_str(&format!("**Target:** {}\n", review.target));
        output.push_str(&format!("**Type:** {:?}\n", review.review_type));
        output.push_str(&format!("**Score:** {:.1}/10\n", review.score));
        output.push('\n');

        if !review.summary.is_empty() {
            output.push_str("## Summary\n\n");
            output.push_str(&review.summary);
            output.push_str("\n\n");
        }

        output.push_str("## Findings\n\n");

        if review.findings.is_empty() {
            output.push_str("No findings. Great job!\n");
        } else {
            let critical = review.critical_count();
            let high = review.high_count();
            output.push_str(&format!(
                "**{}** findings: {} critical, {} high, {} medium, {} low, {} info\n\n",
                review.findings.len(),
                critical,
                high,
                review.get_by_severity(&Severity::Medium).len(),
                review.get_by_severity(&Severity::Low).len(),
                review.get_by_severity(&Severity::Info).len(),
            ));

            for (i, finding) in review.findings.iter().enumerate() {
                output.push_str(&format_finding(i + 1, finding));
            }
        }

        output
    }

    pub fn format_summary(reviews: &[CodeReview]) -> String {
        if reviews.is_empty() {
            return "No reviews to summarize.".to_string();
        }

        let mut output = String::new();
        output.push_str("# Review Summary\n\n");

        let total_findings: usize = reviews.iter().map(|r| r.findings.len()).sum();
        let total_critical: usize = reviews.iter().map(|r| r.critical_count()).sum();
        let total_high: usize = reviews.iter().map(|r| r.high_count()).sum();
        let avg_score: f32 = reviews.iter().map(|r| r.score).sum::<f32>() / reviews.len() as f32;

        output.push_str(&format!("**Reviews:** {}\n", reviews.len()));
        output.push_str(&format!("**Total Findings:** {}\n", total_findings));
        output.push_str(&format!("**Critical:** {}\n", total_critical));
        output.push_str(&format!("**High:** {}\n", total_high));
        output.push_str(&format!("**Average Score:** {:.1}/10\n", avg_score));
        output.push('\n');

        for review in reviews {
            let status = if review.has_critical() {
                "FAIL"
            } else if review.score < 7.0 {
                "WARN"
            } else {
                "PASS"
            };
            output.push_str(&format!(
                "- [{}] {} (score: {:.1}, findings: {})\n",
                status,
                review.target,
                review.score,
                review.findings.len()
            ));
        }

        output
    }

    pub fn format_json(review: &CodeReview) -> Value {
        serde_json::json!({
            "id": review.id.to_string(),
            "target": review.target,
            "review_type": format!("{:?}", review.review_type),
            "score": review.score,
            "summary": review.summary,
            "findings": review.findings.iter().map(|f| serde_json::json!({
                "severity": format!("{:?}", f.severity),
                "category": f.category,
                "file": f.file,
                "line": f.line,
                "message": f.message,
                "suggestion": f.suggestion,
            })).collect::<Vec<_>>(),
            "critical_count": review.critical_count(),
            "high_count": review.high_count(),
            "has_critical": review.has_critical(),
        })
    }
}

fn format_finding(index: usize, finding: &Finding) -> String {
    let mut output = String::new();

    let severity_emoji = match finding.severity {
        Severity::Critical => "🔴",
        Severity::High => "🟠",
        Severity::Medium => "🟡",
        Severity::Low => "🔵",
        Severity::Info => "⚪",
    };

    output.push_str(&format!(
        "### {}. {} [{}]\n\n",
        index,
        severity_emoji,
        format!("{:?}", finding.severity).to_uppercase()
    ));

    output.push_str(&format!("- **Category:** {}\n", finding.category));
    output.push_str(&format!("- **File:** `{}`", finding.file));
    if let Some(line) = finding.line {
        output.push_str(&format!(":{}", line));
    }
    output.push('\n');
    output.push_str(&format!("- **Message:** {}\n", finding.message));

    if let Some(suggestion) = &finding.suggestion {
        output.push_str(&format!("- **Suggestion:** {}\n", suggestion));
    }

    output.push('\n');
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::ReviewType;

    fn sample_review() -> CodeReview {
        let mut review = CodeReview::new("src/main.rs", ReviewType::Security);
        review.add_finding(
            Finding::new(
                Severity::Critical,
                "hardcoded-secret",
                "src/main.rs",
                "Hardcoded API key",
            )
            .with_line(10)
            .with_suggestion("Use env vars"),
        );
        review.add_finding(
            Finding::new(Severity::Low, "style", "src/main.rs", "Missing semicolon")
                .with_line(25)
                .with_suggestion("Add semicolon"),
        );
        review.set_summary("Review found 2 issues.");
        review
    }

    #[test]
    fn test_format_review_contains_header() {
        let review = sample_review();
        let output = ReviewReporter::format_review(&review);
        assert!(output.contains("# Code Review Report"));
    }

    #[test]
    fn test_format_review_contains_findings() {
        let review = sample_review();
        let output = ReviewReporter::format_review(&review);
        assert!(output.contains("Hardcoded API key"));
        assert!(output.contains("Missing semicolon"));
    }

    #[test]
    fn test_format_review_contains_score() {
        let review = sample_review();
        let output = ReviewReporter::format_review(&review);
        assert!(output.contains("Score:"));
    }

    #[test]
    fn test_format_review_contains_summary() {
        let review = sample_review();
        let output = ReviewReporter::format_review(&review);
        assert!(output.contains("Review found 2 issues."));
    }

    #[test]
    fn test_format_review_empty_findings() {
        let review = CodeReview::new("clean.rs", ReviewType::General);
        let output = ReviewReporter::format_review(&review);
        assert!(output.contains("No findings"));
    }

    #[test]
    fn test_format_summary_multiple_reviews() {
        let r1 = sample_review();
        let mut r2 = CodeReview::new("src/lib.rs", ReviewType::General);
        r2.add_finding(Finding::new(
            Severity::Medium,
            "perf",
            "src/lib.rs",
            "Slow loop",
        ));
        let reviews = vec![r1, r2];
        let output = ReviewReporter::format_summary(&reviews);
        assert!(output.contains("# Review Summary"));
        assert!(output.contains("**Reviews:** 2"));
    }

    #[test]
    fn test_format_summary_empty() {
        let output = ReviewReporter::format_summary(&[]);
        assert!(output.contains("No reviews"));
    }

    #[test]
    fn test_format_json_valid() {
        let review = sample_review();
        let json = ReviewReporter::format_json(&review);
        assert!(json.get("id").is_some());
        assert!(json.get("findings").is_some());
        assert_eq!(json["critical_count"], 1);
        assert_eq!(json["high_count"], 0);
        assert_eq!(json["has_critical"], true);
    }

    #[test]
    fn test_format_json_findings_array() {
        let review = sample_review();
        let json = ReviewReporter::format_json(&review);
        let findings = json["findings"].as_array().unwrap();
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0]["severity"], "Critical");
        assert_eq!(findings[0]["file"], "src/main.rs");
    }

    #[test]
    fn test_format_review_line_numbers() {
        let review = sample_review();
        let output = ReviewReporter::format_review(&review);
        assert!(output.contains(":10"));
        assert!(output.contains(":25"));
    }
}
