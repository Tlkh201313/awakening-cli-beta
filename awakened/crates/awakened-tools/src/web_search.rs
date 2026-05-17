//! Minimal web search via DuckDuckGo Instant Answer API (no API key).

use std::collections::HashMap;

use anyhow::Result;
use reqwest::Url;
use serde_json::Value;

use crate::tool::{Tool, ToolParam, ToolParamType, ToolResult};

pub struct WebSearchTool;

#[async_trait::async_trait]
impl Tool for WebSearchTool {
    fn name(&self) -> &str {
        "web_search"
    }

    fn description(&self) -> &str {
        "Search the web (DuckDuckGo instant answers; best-effort)"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "query".to_string(),
            param_type: ToolParamType::String,
            description: "Search query".to_string(),
            required: true,
            default: None,
        }]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let query = match params.get("query").and_then(|v| v.as_str()) {
            Some(q) if !q.trim().is_empty() => q.trim(),
            _ => return Ok(ToolResult::error("Missing required parameter: query")),
        };

        let url = Url::parse_with_params(
            "https://api.duckduckgo.com/",
            &[
                ("q", query),
                ("format", "json"),
                ("no_html", "1"),
                ("skip_disambig", "1"),
            ],
        )?;

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .user_agent("awakened-cli/1")
            .build()?;

        let resp = client.get(url).send().await?;
        if !resp.status().is_success() {
            return Ok(ToolResult::error(format!(
                "HTTP {}",
                resp.status()
            )));
        }
        let txt = resp.text().await?;
        let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);

        let mut out = String::new();
        if let Some(a) = v.get("AbstractText").and_then(|x| x.as_str()) {
            if !a.is_empty() {
                out.push_str(a);
                out.push('\n');
            }
        }
        if let Some(u) = v.get("AbstractURL").and_then(|x| x.as_str()) {
            if !u.is_empty() {
                out.push_str("Source: ");
                out.push_str(u);
                out.push('\n');
            }
        }
        if out.trim().is_empty() {
            if let Some(topics) = v.get("RelatedTopics").and_then(|x| x.as_array()) {
                for t in topics.iter().take(5) {
                    if let Some(text) = t.get("Text").and_then(|x| x.as_str()) {
                        out.push_str(text);
                        out.push('\n');
                    }
                }
            }
        }

        if out.trim().is_empty() {
            Ok(ToolResult::success(format!(
                "(no instant answer) raw keys: {:?}",
                v.as_object().map(|m| m.keys().collect::<Vec<_>>())
            )))
        } else {
            Ok(ToolResult::success(out))
        }
    }
}
