use async_trait::async_trait;
use serde_json::Value;
use std::collections::HashMap;
use tracing::info;

use awakened_tools::{Tool, ToolParam, ToolParamType, ToolResult};

use crate::reporter::ReviewReporter;
use crate::review::{CodeReview, Finding, ReviewType, Severity};
use crate::security::SecurityScanner;

fn get_str(params: &HashMap<String, Value>, key: &str) -> Option<String> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

#[derive(Debug)]
pub struct CodeReviewTool;

#[async_trait]
impl Tool for CodeReviewTool {
    fn name(&self) -> &str {
        "code_review"
    }

    fn description(&self) -> &str {
        "Perform a general code review on a file or diff"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "file".to_string(),
                description: "File path to review".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
            ToolParam {
                name: "content".to_string(),
                description: "File content to review".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
            ToolParam {
                name: "diff".to_string(),
                description: "Git diff text to review".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> anyhow::Result<ToolResult> {
        let scanner = SecurityScanner::new();
        let file = get_str(&params, "file").unwrap_or_else(|| "unknown".into());
        let mut review = CodeReview::new(&file, ReviewType::General);

        if let Some(content) = get_str(&params, "content") {
            let findings = scanner.scan_file(&file, &content);
            for f in findings {
                review.add_finding(f);
            }
        }

        if let Some(diff) = get_str(&params, "diff") {
            let findings = scanner.scan_diff(&diff);
            for f in findings {
                review.add_finding(f);
            }
        }

        review.set_summary(format!(
            "Reviewed {} with {} findings",
            review.target,
            review.findings.len()
        ));

        info!(
            review_id = %review.id,
            target = %review.target,
            findings = review.findings.len(),
            score = review.score,
            "code review completed"
        );

        Ok(ToolResult::success(serde_json::to_string_pretty(
            &ReviewReporter::format_json(&review),
        )?))
    }
}

#[derive(Debug)]
pub struct SecurityReviewTool;

#[async_trait]
impl Tool for SecurityReviewTool {
    fn name(&self) -> &str {
        "security_review"
    }

    fn description(&self) -> &str {
        "Security scan for hardcoded secrets, injections, and vulnerabilities"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "file".to_string(),
                description: "File path to scan".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
            ToolParam {
                name: "content".to_string(),
                description: "File content to scan".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
            ToolParam {
                name: "diff".to_string(),
                description: "Git diff text to scan".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> anyhow::Result<ToolResult> {
        let scanner = SecurityScanner::new();
        let file = get_str(&params, "file").unwrap_or_else(|| "unknown".into());
        let mut review = CodeReview::new(&file, ReviewType::Security);

        if let Some(content) = get_str(&params, "content") {
            let findings = scanner.scan_file(&file, &content);
            for f in findings {
                review.add_finding(f);
            }
        }

        if let Some(diff) = get_str(&params, "diff") {
            let findings = scanner.scan_diff(&diff);
            for f in findings {
                review.add_finding(f);
            }
        }

        review.set_summary(format!(
            "Security scan of {} found {} issues",
            review.target,
            review.findings.len()
        ));

        info!(
            review_id = %review.id,
            target = %review.target,
            security_findings = review.findings.len(),
            score = review.score,
            "security review completed"
        );

        Ok(ToolResult::success(serde_json::to_string_pretty(
            &ReviewReporter::format_json(&review),
        )?))
    }
}

#[derive(Debug)]
pub struct PerformanceReviewTool;

#[async_trait]
impl Tool for PerformanceReviewTool {
    fn name(&self) -> &str {
        "performance_review"
    }

    fn description(&self) -> &str {
        "Performance review for inefficient patterns"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "file".to_string(),
                description: "File path to review".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
            ToolParam {
                name: "content".to_string(),
                description: "File content to review".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> anyhow::Result<ToolResult> {
        let file = get_str(&params, "file").unwrap_or_else(|| "unknown".into());
        let mut review = CodeReview::new(&file, ReviewType::Performance);

        if let Some(content) = get_str(&params, "content") {
            let perf_patterns = [
                (
                    regex::Regex::new(r"(?i)\.clone\(\)").unwrap(),
                    "unnecessary-clone",
                    "Consider using references instead of cloning",
                    Severity::Medium,
                ),
                (
                    regex::Regex::new(r"(?i)unwrap\(\)").unwrap(),
                    "unwrap-in-hot-path",
                    "Use expect() with message or proper error handling",
                    Severity::Low,
                ),
                (
                    regex::Regex::new(r"(?i)for.*\.iter\(\)\.collect").unwrap(),
                    "inefficient-collect",
                    "Consider using iterators directly or pre-allocating with with_capacity()",
                    Severity::Medium,
                ),
                (
                    regex::Regex::new(r"(?i)String::from|\.to_string\(\)").unwrap(),
                    "string-allocation",
                    "Consider using &str or Cow<str> to reduce allocations",
                    Severity::Info,
                ),
            ];

            for (pattern, category, suggestion, severity) in &perf_patterns {
                for mat in pattern.find_iter(&content) {
                    let line = content[..mat.start()].lines().count();
                    review.add_finding(
                        Finding::new(
                            severity.clone(),
                            *category,
                            &file,
                            format!("Performance: {}", mat.as_str()),
                        )
                        .with_line(line)
                        .with_suggestion(*suggestion),
                    );
                }
            }
        }

        review.set_summary(format!(
            "Performance review of {} found {} issues",
            review.target,
            review.findings.len()
        ));

        info!(
            review_id = %review.id,
            target = %review.target,
            perf_findings = review.findings.len(),
            score = review.score,
            "performance review completed"
        );

        Ok(ToolResult::success(serde_json::to_string_pretty(
            &ReviewReporter::format_json(&review),
        )?))
    }
}

#[derive(Debug)]
pub struct StyleReviewTool;

#[async_trait]
impl Tool for StyleReviewTool {
    fn name(&self) -> &str {
        "style_review"
    }

    fn description(&self) -> &str {
        "Style and formatting review"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "file".to_string(),
                description: "File path to review".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
            ToolParam {
                name: "content".to_string(),
                description: "File content to review".to_string(),
                param_type: ToolParamType::String,
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> anyhow::Result<ToolResult> {
        let file = get_str(&params, "file").unwrap_or_else(|| "unknown".into());
        let mut review = CodeReview::new(&file, ReviewType::Style);

        if let Some(content) = get_str(&params, "content") {
            let style_patterns = [
                (
                    regex::Regex::new(r"    ").unwrap(),
                    "tab-vs-space",
                    "Consider using tabs for indentation",
                    Severity::Info,
                ),
                (
                    regex::Regex::new(r"[ \t]+$").unwrap(),
                    "trailing-whitespace",
                    "Remove trailing whitespace",
                    Severity::Info,
                ),
                (
                    regex::Regex::new(r".{120,}").unwrap(),
                    "long-line",
                    "Line exceeds 120 characters",
                    Severity::Low,
                ),
            ];

            for (pattern, category, suggestion, severity) in &style_patterns {
                for (line_idx, line) in content.lines().enumerate() {
                    if pattern.is_match(line) {
                        review.add_finding(
                            Finding::new(
                                severity.clone(),
                                *category,
                                &file,
                                format!("Style: {}", line.trim()),
                            )
                            .with_line(line_idx + 1)
                            .with_suggestion(*suggestion),
                        );
                    }
                }
            }
        }

        review.set_summary(format!(
            "Style review of {} found {} issues",
            review.target,
            review.findings.len()
        ));

        info!(
            review_id = %review.id,
            target = %review.target,
            style_findings = review.findings.len(),
            score = review.score,
            "style review completed"
        );

        Ok(ToolResult::success(serde_json::to_string_pretty(
            &ReviewReporter::format_json(&review),
        )?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn str_val(s: &str) -> Value {
        Value::String(s.to_string())
    }

    fn params(content: &str) -> HashMap<String, Value> {
        let mut map = HashMap::new();
        map.insert("file".to_string(), str_val("test.rs"));
        map.insert("content".to_string(), str_val(content));
        map
    }

    fn diff_params() -> HashMap<String, Value> {
        let mut map = HashMap::new();
        map.insert("file".to_string(), str_val("test.rs"));
        map.insert(
            "diff".to_string(),
            str_val(
                r#"--- a/test.rs
+++ b/test.rs
@@ -1 +1,2 @@
 fn main() {
+    let api_key = "sk-1234567890abcdefghij";
 }"#,
            ),
        );
        map
    }

    #[tokio::test]
    async fn test_code_review_tool_with_content() {
        let tool = CodeReviewTool;
        let result = tool
            .execute(params("password = \"hunter2\";"))
            .await
            .unwrap();
        assert!(result.success);
        let json: Value = serde_json::from_str(&result.output).unwrap();
        assert!(!json["findings"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_code_review_tool_with_diff() {
        let tool = CodeReviewTool;
        let result = tool.execute(diff_params()).await.unwrap();
        assert!(result.success);
        let json: Value = serde_json::from_str(&result.output).unwrap();
        assert!(!json["findings"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_security_review_tool() {
        let tool = SecurityReviewTool;
        let result = tool
            .execute(params("aws_key = \"AKIAIOSFODNN7EXAMPLE\";"))
            .await
            .unwrap();
        assert!(result.success);
        let json: Value = serde_json::from_str(&result.output).unwrap();
        assert!(!json["findings"].as_array().unwrap().is_empty());
        assert_eq!(json["review_type"], "Security");
    }

    #[tokio::test]
    async fn test_performance_review_tool() {
        let tool = PerformanceReviewTool;
        let result = tool
            .execute(params(
                r#"fn test() {
    let x = data.clone();
    let y = result.unwrap();
    let v: Vec<_> = items.iter().collect();
}"#,
            ))
            .await
            .unwrap();
        assert!(result.success);
        let json: Value = serde_json::from_str(&result.output).unwrap();
        assert!(!json["findings"].as_array().unwrap().is_empty());
        assert_eq!(json["review_type"], "Performance");
    }

    #[tokio::test]
    async fn test_style_review_tool() {
        let tool = StyleReviewTool;
        let result = tool
            .execute(params(
                "fn main() {\n    let x = 1;\n                                                                                                                          too long line here\n}",
            ))
            .await
            .unwrap();
        assert!(result.success);
        let json: Value = serde_json::from_str(&result.output).unwrap();
        assert_eq!(json["review_type"], "Style");
    }

    #[tokio::test]
    async fn test_tool_names() {
        assert_eq!(CodeReviewTool.name(), "code_review");
        assert_eq!(SecurityReviewTool.name(), "security_review");
        assert_eq!(PerformanceReviewTool.name(), "performance_review");
        assert_eq!(StyleReviewTool.name(), "style_review");
    }

    #[tokio::test]
    async fn test_tool_parameters() {
        let tool = CodeReviewTool;
        let p = tool.parameters();
        assert!(p.iter().any(|p| p.name == "file"));
        assert!(p.iter().any(|p| p.name == "content"));
        assert!(p.iter().any(|p| p.name == "diff"));
    }

    #[tokio::test]
    async fn test_tool_descriptions() {
        assert!(!CodeReviewTool.description().is_empty());
        assert!(!SecurityReviewTool.description().is_empty());
        assert!(!PerformanceReviewTool.description().is_empty());
        assert!(!StyleReviewTool.description().is_empty());
    }

    #[tokio::test]
    async fn test_clean_content_no_findings() {
        let tool = SecurityReviewTool;
        let result = tool
            .execute(params("fn add(a: i32, b: i32) -> i32 { a + b }"))
            .await
            .unwrap();
        assert!(result.success);
        let json: Value = serde_json::from_str(&result.output).unwrap();
        assert_eq!(json["findings"].as_array().unwrap().len(), 0);
    }
}
