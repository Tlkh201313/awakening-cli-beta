use std::collections::HashMap;

use anyhow::Result;
use serde_json::Value;
use tracing::{debug, warn};

use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};

use crate::error::WebError;

const DEFAULT_MAX_LENGTH: usize = 10_000;
const FETCH_TIMEOUT_SECS: u64 = 10;
const MAX_REDIRECTS: usize = 5;

/// Allowed content types for web fetch
const ALLOWED_CONTENT_TYPES: &[&str] = &[
    "text/html",
    "text/plain",
    "application/json",
    "text/markdown",
    "application/xml",
    "text/xml",
];

/// Known binary content type prefixes to reject
const BINARY_PREFIXES: &[&str] = &[
    "image/",
    "audio/",
    "video/",
    "application/octet-stream",
    "application/pdf",
    "application/zip",
    "application/gzip",
    "application/x-",
    "font/",
];

/// WebFetchTool — fetches a URL and returns content as markdown-like text
pub struct WebFetchTool {
    client: reqwest::Client,
}

impl WebFetchTool {
    pub fn new() -> std::result::Result<Self, WebError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(FETCH_TIMEOUT_SECS))
            .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
            .user_agent("Mozilla/5.0 (compatible; AWAKENED/0.1)")
            .build()
            .map_err(WebError::HttpError)?;
        Ok(Self { client })
    }

    /// Validate that a URL is well-formed
    fn validate_url(url: &str) -> std::result::Result<(), WebError> {
        if url.is_empty() {
            return Err(WebError::InvalidUrl("URL is empty".to_string()));
        }

        // Must have a protocol
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(WebError::InvalidUrl(format!(
                "URL must start with http:// or https://: {}",
                url
            )));
        }

        // Basic URL parsing check
        match reqwest::Url::parse(url) {
            Ok(_) => Ok(()),
            Err(e) => Err(WebError::InvalidUrl(format!("Invalid URL: {}", e))),
        }
    }

    /// Check if a content type is allowed
    fn is_content_type_allowed(content_type: &str) -> bool {
        let ct_lower = content_type.to_lowercase();
        let ct = ct_lower.split(';').next().unwrap_or("").trim();

        // Reject known binary types
        for prefix in BINARY_PREFIXES {
            if ct.starts_with(prefix) {
                return false;
            }
        }

        // Allow known text types
        ALLOWED_CONTENT_TYPES.contains(&ct)
    }

    /// Convert HTML to markdown-like text
    fn html_to_markdown(html: &str) -> String {
        html2md::parse_html(html)
    }

    /// Fetch a URL and return content
    async fn fetch_url(&self, url: &str, max_length: usize) -> Result<String, WebError> {
        debug!(url = %url, max_length = max_length, "fetching URL");

        let resp = self.client.get(url).send().await.map_err(|e| {
            if e.is_timeout() {
                WebError::Timeout
            } else if e.is_redirect() {
                warn!(url = %url, "too many redirects");
                WebError::HttpError(e)
            } else {
                WebError::HttpError(e)
            }
        })?;

        // Check content type
        if let Some(content_type) = resp.headers().get(reqwest::header::CONTENT_TYPE) {
            let ct_str = content_type.to_str().unwrap_or("");
            if !Self::is_content_type_allowed(ct_str) {
                return Err(WebError::ContentTypeRejected(format!(
                    "Content type '{}' is not allowed (binary or unsupported)",
                    ct_str
                )));
            }
        }

        let text = resp.text().await.map_err(WebError::HttpError)?;

        // Convert HTML to markdown if content type is HTML
        let content = if text.trim_start().starts_with("<!DOCTYPE")
            || text.trim_start().starts_with("<html")
            || text.trim_start().starts_with("<?xml")
        {
            Self::html_to_markdown(&text)
        } else {
            text
        };

        // Truncate to max_length
        if content.len() > max_length {
            Ok(content[..max_length].to_string())
        } else {
            Ok(content)
        }
    }
}

impl Default for WebFetchTool {
    fn default() -> Self {
        Self::new().expect("WebFetchTool: failed to build HTTP client (check TLS availability)")
    }
}

#[async_trait::async_trait]
impl Tool for WebFetchTool {
    fn name(&self) -> &str {
        "web_fetch"
    }

    fn description(&self) -> &str {
        "Fetch a web page and return its content as markdown-like text. Supports HTTP/HTTPS URLs with automatic HTML-to-markdown conversion."
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "url".to_string(),
                param_type: ToolParamType::String,
                description: "The URL to fetch (must start with http:// or https://)".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "max_length".to_string(),
                param_type: ToolParamType::Integer,
                description: "Maximum number of characters to return (default: 10000)".to_string(),
                required: false,
                default: Some(Value::Number(DEFAULT_MAX_LENGTH.into())),
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let url = match params.get("url").and_then(|v| v.as_str()) {
            Some(u) if !u.is_empty() => u.to_string(),
            _ => {
                return Ok(ToolResult::error(
                    "Missing or empty required parameter: url",
                ))
            }
        };

        let max_length = params
            .get("max_length")
            .and_then(|v| v.as_i64())
            .filter(|&n| n > 0)
            .unwrap_or(DEFAULT_MAX_LENGTH as i64) as usize;

        debug!(url = %url, max_length = max_length, "executing web_fetch");

        // Validate URL
        if let Err(e) = Self::validate_url(&url) {
            return Ok(ToolResult::error(e.to_string()));
        }

        match self.fetch_url(&url, max_length).await {
            Ok(content) => {
                let metadata = serde_json::json!({
                    "url": url,
                    "content_length": content.len(),
                    "truncated": content.len() >= max_length,
                });
                Ok(ToolResult::success(content).with_metadata(metadata))
            }
            Err(e) => Ok(ToolResult::error(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_url_valid() {
        assert!(WebFetchTool::validate_url("https://example.com").is_ok());
        assert!(WebFetchTool::validate_url("http://example.com/path?q=1").is_ok());
        assert!(WebFetchTool::validate_url("https://sub.example.com:8080/page").is_ok());
    }

    #[test]
    fn test_validate_url_empty() {
        let err = WebFetchTool::validate_url("").unwrap_err();
        assert!(matches!(err, WebError::InvalidUrl(_)));
    }

    #[test]
    fn test_validate_url_no_protocol() {
        let err = WebFetchTool::validate_url("example.com").unwrap_err();
        assert!(matches!(err, WebError::InvalidUrl(_)));
        assert!(err.to_string().contains("http://"));
    }

    #[test]
    fn test_validate_url_ftp_rejected() {
        let err = WebFetchTool::validate_url("ftp://example.com").unwrap_err();
        assert!(matches!(err, WebError::InvalidUrl(_)));
    }

    #[test]
    fn test_is_content_type_allowed_text() {
        assert!(WebFetchTool::is_content_type_allowed("text/html"));
        assert!(WebFetchTool::is_content_type_allowed(
            "text/html; charset=utf-8"
        ));
        assert!(WebFetchTool::is_content_type_allowed("text/plain"));
        assert!(WebFetchTool::is_content_type_allowed("application/json"));
        assert!(WebFetchTool::is_content_type_allowed("text/markdown"));
        assert!(WebFetchTool::is_content_type_allowed("application/xml"));
    }

    #[test]
    fn test_is_content_type_allowed_binary_rejected() {
        assert!(!WebFetchTool::is_content_type_allowed("image/png"));
        assert!(!WebFetchTool::is_content_type_allowed("image/jpeg"));
        assert!(!WebFetchTool::is_content_type_allowed("audio/mpeg"));
        assert!(!WebFetchTool::is_content_type_allowed("video/mp4"));
        assert!(!WebFetchTool::is_content_type_allowed(
            "application/octet-stream"
        ));
        assert!(!WebFetchTool::is_content_type_allowed("application/pdf"));
        assert!(!WebFetchTool::is_content_type_allowed("application/zip"));
        assert!(!WebFetchTool::is_content_type_allowed("application/gzip"));
        assert!(!WebFetchTool::is_content_type_allowed("font/woff2"));
        assert!(!WebFetchTool::is_content_type_allowed(
            "application/x-executable"
        ));
    }

    #[test]
    fn test_html_to_markdown_basic() {
        let html = "<h1>Hello</h1><p>World</p>";
        let md = WebFetchTool::html_to_markdown(html);
        assert!(md.contains("Hello"));
        assert!(md.contains("World"));
    }

    #[test]
    fn test_html_to_markdown_strips_tags() {
        let html = "<div><span>test</span></div>";
        let md = WebFetchTool::html_to_markdown(html);
        assert!(md.contains("test"));
        assert!(!md.contains("<span>"));
    }

    #[test]
    fn test_html_to_markdown_links() {
        let html = r#"<a href="https://example.com">click here</a>"#;
        let md = WebFetchTool::html_to_markdown(html);
        assert!(md.contains("click here"));
    }

    #[test]
    fn test_html_to_markdown_empty() {
        let md = WebFetchTool::html_to_markdown("");
        assert!(md.is_empty());
    }

    #[tokio::test]
    async fn test_execute_missing_url() {
        let tool = WebFetchTool::new().unwrap();
        let result = tool.execute(HashMap::new()).await.unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("url"));
    }

    #[tokio::test]
    async fn test_execute_empty_url() {
        let tool = WebFetchTool::new().unwrap();
        let result = tool
            .execute(HashMap::from([(
                "url".to_string(),
                Value::String("".to_string()),
            )]))
            .await
            .unwrap();
        assert!(!result.success);
    }

    #[tokio::test]
    async fn test_execute_invalid_url() {
        let tool = WebFetchTool::new().unwrap();
        let result = tool
            .execute(HashMap::from([(
                "url".to_string(),
                Value::String("not-a-url".to_string()),
            )]))
            .await
            .unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("http://"));
    }

    #[tokio::test]
    async fn test_execute_ftp_url_rejected() {
        let tool = WebFetchTool::new().unwrap();
        let result = tool
            .execute(HashMap::from([(
                "url".to_string(),
                Value::String("ftp://example.com".to_string()),
            )]))
            .await
            .unwrap();
        assert!(!result.success);
    }
}
