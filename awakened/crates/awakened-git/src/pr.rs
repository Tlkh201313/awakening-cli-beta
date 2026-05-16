use std::collections::HashMap;

use anyhow::Result;
use serde_json::Value;

use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};

async fn gh_available() -> bool {
    tokio::process::Command::new("gh")
        .arg("--version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false)
}

async fn create_pr_gh(
    title: &str,
    body: Option<&str>,
    base: Option<&str>,
    draft: bool,
) -> Result<ToolResult> {
    let mut cmd = tokio::process::Command::new("gh");
    cmd.arg("pr").arg("create").arg("--title").arg(title);

    if let Some(b) = body {
        cmd.arg("--body").arg(b);
    }

    if let Some(base_branch) = base {
        cmd.arg("--base").arg(base_branch);
    }

    if draft {
        cmd.arg("--draft");
    }

    let output = cmd.output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let exit_code = output.status.code().unwrap_or(-1);

    let metadata = serde_json::json!({
        "title": title,
        "draft": draft,
        "exit_code": exit_code,
    });

    if exit_code == 0 {
        let pr_url = stdout
            .lines()
            .find(|line| line.contains("github.com"))
            .unwrap_or(&stdout)
            .trim()
            .to_string();

        Ok(ToolResult::success(format!("PR created: {}", pr_url))
            .with_metadata(metadata))
    } else {
        Ok(ToolResult::error(format!(
            "Failed to create PR via gh: {}",
            stderr
        ))
        .with_metadata(metadata))
    }
}

async fn create_pr_git_fallback(
    title: &str,
    body: Option<&str>,
    base: Option<&str>,
) -> Result<ToolResult> {
    let current_branch = tokio::process::Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .await?;

    let head = String::from_utf8_lossy(&current_branch.stdout)
        .trim()
        .to_string();

    let base_branch = base.unwrap_or("main");
    let body_text = body.unwrap_or(title);

    let metadata = serde_json::json!({
        "title": title,
        "head": head,
        "base": base_branch,
        "method": "git_fallback",
    });

    Ok(ToolResult::error(format!(
        "GitHub CLI (gh) not available. To create a PR manually:\n\
         git push origin {}\n\
         Then visit: https://github.com/compare/{}...{}?title={}&body={}",
        head,
        base_branch,
        head,
        url_encode(title),
        url_encode(body_text),
    ))
    .with_metadata(metadata))
}

fn url_encode(s: &str) -> String {
    urlencoding::encode(s).to_string()
}

pub struct GitHubPRTool;

impl Default for GitHubPRTool {
    fn default() -> Self {
        Self::new()
    }
}

impl GitHubPRTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl Tool for GitHubPRTool {
    fn name(&self) -> &str {
        "github_pr"
    }

    fn description(&self) -> &str {
        "Create a GitHub pull request via gh CLI (falls back to instructions if gh unavailable)"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "title".to_string(),
                param_type: ToolParamType::String,
                description: "Pull request title".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "body".to_string(),
                param_type: ToolParamType::String,
                description: "Pull request description/body".to_string(),
                required: false,
                default: None,
            },
            ToolParam {
                name: "base".to_string(),
                param_type: ToolParamType::String,
                description: "Target branch (default: main)".to_string(),
                required: false,
                default: None,
            },
            ToolParam {
                name: "draft".to_string(),
                param_type: ToolParamType::Boolean,
                description: "Create as draft PR".to_string(),
                required: false,
                default: Some(Value::Bool(false)),
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let title = match params.get("title").and_then(|v| v.as_str()) {
            Some(t) => t.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: title")),
        };

        let body = params.get("body").and_then(|v| v.as_str());
        let base = params.get("base").and_then(|v| v.as_str());
        let draft = params
            .get("draft")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if gh_available().await {
            create_pr_gh(&title, body, base, draft).await
        } else {
            create_pr_git_fallback(&title, body, base).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encodes_special_chars() {
        assert_eq!(url_encode("hello world"), "hello%20world");
        assert_eq!(url_encode("fix: bug #42"), "fix%3A%20bug%20%2342");
    }

    #[test]
    fn url_encodes_empty_string() {
        assert_eq!(url_encode(""), "");
    }
}
