use std::collections::HashMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tracing::debug;

use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};

use crate::error::WebError;

const DEFAULT_MAX_RESULTS: usize = 8;
const SEARCH_TIMEOUT_SECS: u64 = 10;

/// A single search result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// WebSearchTool — searches the web using DuckDuckGo HTML interface
pub struct WebSearchTool {
    client: reqwest::Client,
}

impl WebSearchTool {
    pub fn new() -> std::result::Result<Self, WebError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
            .user_agent("Mozilla/5.0 (compatible; AWAKENED/0.1)")
            .build()
            .map_err(WebError::HttpError)?;
        Ok(Self { client })
    }

    /// Check if a domain passes the domain filter
    fn passes_domain_filter(
        url: &str,
        include_domains: &[String],
        exclude_domains: &[String],
    ) -> bool {
        let domain = match extract_domain(url) {
            Some(d) => d,
            None => return false,
        };

        if !include_domains.is_empty() {
            return include_domains.iter().any(|d| domain_matches(&domain, d));
        }

        if !exclude_domains.is_empty() {
            return !exclude_domains.iter().any(|d| domain_matches(&domain, d));
        }

        true
    }

    /// Perform a search via DuckDuckGo HTML interface
    async fn search_duckduckgo(&self, query: &str) -> Result<Vec<SearchResult>, WebError> {
        let url = format!(
            "https://html.duckduckgo.com/html/?q={}",
            urlencoding::encode(query)
        );

        debug!(url = %url, "searching DuckDuckGo");

        let resp = self
            .client
            .get(&url)
            .header("Accept", "text/html")
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    WebError::Timeout
                } else {
                    WebError::HttpError(e)
                }
            })?;

        let html = resp.text().await.map_err(WebError::HttpError)?;
        Ok(parse_duckduckgo_results(&html))
    }
}

impl Default for WebSearchTool {
    fn default() -> Self {
        Self::new().expect("WebSearchTool: failed to build HTTP client (check TLS availability)")
    }
}

#[async_trait::async_trait]
impl Tool for WebSearchTool {
    fn name(&self) -> &str {
        "web_search"
    }

    fn description(&self) -> &str {
        "Search the web using DuckDuckGo. Returns structured results with title, URL, and snippet."
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "query".to_string(),
                param_type: ToolParamType::String,
                description: "The search query".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "max_results".to_string(),
                param_type: ToolParamType::Integer,
                description: "Maximum number of results to return (default: 8)".to_string(),
                required: false,
                default: Some(Value::Number(DEFAULT_MAX_RESULTS.into())),
            },
            ToolParam {
                name: "include_domains".to_string(),
                param_type: ToolParamType::Array,
                description: "Only include results from these domains (optional)".to_string(),
                required: false,
                default: Some(Value::Array(vec![])),
            },
            ToolParam {
                name: "exclude_domains".to_string(),
                param_type: ToolParamType::Array,
                description: "Exclude results from these domains (optional)".to_string(),
                required: false,
                default: Some(Value::Array(vec![])),
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let query = match params.get("query").and_then(|v| v.as_str()) {
            Some(q) if !q.is_empty() => q.to_string(),
            _ => {
                return Ok(ToolResult::error(
                    "Missing or empty required parameter: query",
                ))
            }
        };

        let max_results = params
            .get("max_results")
            .and_then(|v| v.as_i64())
            .filter(|&n| n > 0)
            .unwrap_or(DEFAULT_MAX_RESULTS as i64) as usize;

        let include_domains = extract_string_array(params.get("include_domains"));
        let exclude_domains = extract_string_array(params.get("exclude_domains"));

        debug!(
            query = %query,
            max_results = max_results,
            include_domains = ?include_domains,
            exclude_domains = ?exclude_domains,
            "executing web_search"
        );

        match self.search_duckduckgo(&query).await {
            Ok(results) => {
                let filtered: Vec<SearchResult> = results
                    .into_iter()
                    .filter(|r| {
                        Self::passes_domain_filter(&r.url, &include_domains, &exclude_domains)
                    })
                    .take(max_results)
                    .collect();

                if filtered.is_empty() {
                    Ok(ToolResult::error("No results found"))
                } else {
                    let output = serde_json::to_string_pretty(&filtered).unwrap_or_default();
                    let metadata = serde_json::json!({
                        "query": query,
                        "result_count": filtered.len(),
                        "max_results": max_results,
                    });
                    Ok(ToolResult::success(output).with_metadata(metadata))
                }
            }
            Err(e) => Ok(ToolResult::error(e.to_string())),
        }
    }
}

/// Extract domain from a URL
fn extract_domain(url: &str) -> Option<String> {
    // Simple domain extraction: find :// then take until / or : or end
    let after_protocol = url.find("://").map(|i| &url[i + 3..]).unwrap_or(url);
    let domain_end = after_protocol.find('/').unwrap_or(after_protocol.len());
    let host = &after_protocol[..domain_end];
    // Remove port if present
    let domain = host.split(':').next().unwrap_or(host);
    if domain.is_empty() {
        None
    } else {
        Some(domain.to_lowercase())
    }
}

/// Check if a domain matches a filter pattern (supports prefix matching)
fn domain_matches(domain: &str, pattern: &str) -> bool {
    let pattern = pattern.to_lowercase();
    domain == pattern || domain.ends_with(&format!(".{}", pattern))
}

/// Parse DuckDuckGo HTML search results
fn parse_duckduckgo_results(html: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();

    // DuckDuckGo HTML results are in div.result__body elements
    // Each has: a.result__a (link with title+url), div.result__snippet
    // We use a simple regex-like approach with string searching

    let mut pos = 0;
    while let Some(body_start) = html[pos..].find("class=\"result__a\"") {
        let abs_start = pos + body_start;

        // Find the href
        if let Some(href_start) = html[abs_start..].find("href=\"") {
            let abs_href = abs_start + href_start + 6;
            if let Some(href_end) = html[abs_href..].find('"') {
                let raw_url = &html[abs_href..abs_href + href_end];
                // DuckDuckGo uses redirect URLs, extract the actual URL
                let url = extract_ddg_url(raw_url);

                // Find the title (text between > and </a>)
                if let Some(title_start) = html[abs_href + href_end..].find('>') {
                    let abs_title = abs_href + href_end + title_start + 1;
                    if let Some(title_end) = html[abs_title..].find("</a>") {
                        let title = html_escape::decode_html_entities(
                            &html[abs_title..abs_title + title_end],
                        )
                        .to_string();

                        // Find the snippet
                        let mut snippet = String::new();
                        if let Some(snip_marker) =
                            html[abs_title + title_end..].find("class=\"result__snippet\"")
                        {
                            let abs_snip = abs_title + title_end + snip_marker;
                            if let Some(snip_start) = html[abs_snip..].find('>') {
                                let abs_snip_text = abs_snip + snip_start + 1;
                                if let Some(snip_end) = html[abs_snip_text..].find("</div>") {
                                    snippet = html_escape::decode_html_entities(
                                        &html[abs_snip_text..abs_snip_text + snip_end],
                                    )
                                    .to_string();
                                    // Clean up whitespace
                                    snippet =
                                        snippet.split_whitespace().collect::<Vec<_>>().join(" ");
                                }
                            }
                        }

                        if !title.is_empty() && !url.is_empty() {
                            results.push(SearchResult {
                                title,
                                url,
                                snippet,
                            });
                        }
                    }
                }
            }
        }

        pos = abs_start + 1;
        if results.len() >= 20 {
            break; // Safety limit
        }
    }

    results
}

/// Extract the actual URL from DuckDuckGo's redirect URL
fn extract_ddg_url(raw: &str) -> String {
    // DuckDuckGo uses: https://duckduckgo.com/l/?uddg=ACTUAL_URL&rut=...
    // or sometimes direct URLs
    if raw.contains("/l/?uddg=") || raw.contains("/l/?uddg%3D") {
        if let Some(idx) = raw.find("uddg=") {
            let after = &raw[idx + 5..];
            // URL decode
            let decoded = urlencoding::decode(after).unwrap_or_default();
            // Take until & or end
            return decoded.split('&').next().unwrap_or(&decoded).to_string();
        }
        if let Some(idx) = raw.find("uddg%3D") {
            let after = &raw[idx + 7..];
            let decoded = urlencoding::decode(after).unwrap_or_default();
            return decoded.split('&').next().unwrap_or(&decoded).to_string();
        }
    }
    raw.to_string()
}

/// Extract a string array from a JSON value
fn extract_string_array(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_domain() {
        assert_eq!(
            extract_domain("https://example.com/path"),
            Some("example.com".to_string())
        );
        assert_eq!(
            extract_domain("http://sub.example.com:8080/page"),
            Some("sub.example.com".to_string())
        );
        assert_eq!(
            extract_domain("example.com/no-protocol"),
            Some("example.com".to_string())
        );
        assert_eq!(extract_domain(""), None);
    }

    #[test]
    fn test_domain_matches() {
        assert!(domain_matches("example.com", "example.com"));
        assert!(domain_matches("sub.example.com", "example.com"));
        assert!(domain_matches("deep.sub.example.com", "example.com"));
        assert!(!domain_matches("example.com", "other.com"));
        assert!(!domain_matches("example.com", "example"));
    }

    #[test]
    fn test_passes_domain_filter_no_filter() {
        assert!(WebSearchTool::passes_domain_filter(
            "https://example.com/page",
            &[],
            &[]
        ));
    }

    #[test]
    fn test_passes_domain_filter_include() {
        let includes = vec!["example.com".to_string()];
        assert!(WebSearchTool::passes_domain_filter(
            "https://example.com/page",
            &includes,
            &[]
        ));
        assert!(!WebSearchTool::passes_domain_filter(
            "https://other.com/page",
            &includes,
            &[]
        ));
        // Subdomain should match
        assert!(WebSearchTool::passes_domain_filter(
            "https://sub.example.com/page",
            &includes,
            &[]
        ));
    }

    #[test]
    fn test_passes_domain_filter_exclude() {
        let excludes = vec!["spam.com".to_string()];
        assert!(WebSearchTool::passes_domain_filter(
            "https://example.com/page",
            &[],
            &excludes
        ));
        assert!(!WebSearchTool::passes_domain_filter(
            "https://spam.com/page",
            &[],
            &excludes
        ));
        assert!(!WebSearchTool::passes_domain_filter(
            "https://sub.spam.com/page",
            &[],
            &excludes
        ));
    }

    #[test]
    fn test_passes_domain_filter_include_and_exclude() {
        let includes = vec!["allowed.com".to_string()];
        let excludes = vec!["bad.allowed.com".to_string()];
        // Include takes precedence
        assert!(WebSearchTool::passes_domain_filter(
            "https://allowed.com/page",
            &includes,
            &excludes
        ));
        assert!(!WebSearchTool::passes_domain_filter(
            "https://other.com/page",
            &includes,
            &excludes
        ));
    }

    #[test]
    fn test_extract_ddg_url_direct() {
        assert_eq!(
            extract_ddg_url("https://example.com/page"),
            "https://example.com/page"
        );
    }

    #[test]
    fn test_extract_ddg_url_redirect() {
        let redirect = "https://duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fpage&rut=abc";
        let result = extract_ddg_url(redirect);
        assert_eq!(result, "https://example.com/page");
    }

    #[test]
    fn test_extract_string_array_valid() {
        let val = Value::Array(vec![
            Value::String("a".to_string()),
            Value::String("b".to_string()),
        ]);
        let result = extract_string_array(Some(&val));
        assert_eq!(result, vec!["a", "b"]);
    }

    #[test]
    fn test_extract_string_array_empty() {
        assert!(extract_string_array(None).is_empty());
        assert!(extract_string_array(Some(&Value::Null)).is_empty());
        assert!(extract_string_array(Some(&Value::String("x".to_string()))).is_empty());
    }

    #[test]
    fn test_parse_duckduckgo_results_empty() {
        let results = parse_duckduckgo_results("<html></html>");
        assert!(results.is_empty());
    }

    #[test]
    fn test_parse_duckduckgo_results_mock() {
        let html = r#"
            <div class="result__body">
                <a class="result__a" href="https://example.com/page">Example Title</a>
                <div class="result__snippet">This is an example snippet.</div>
            </div>
        "#;
        let results = parse_duckduckgo_results(html);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Example Title");
        assert_eq!(results[0].snippet, "This is an example snippet.");
    }

    #[test]
    fn test_parse_duckduckgo_results_multiple() {
        let html = r#"
            <div class="result__body">
                <a class="result__a" href="https://one.com">One</a>
                <div class="result__snippet">First result</div>
            </div>
            <div class="result__body">
                <a class="result__a" href="https://two.com">Two</a>
                <div class="result__snippet">Second result</div>
            </div>
            <div class="result__body">
                <a class="result__a" href="https://three.com">Three</a>
                <div class="result__snippet">Third result</div>
            </div>
        "#;
        let results = parse_duckduckgo_results(html);
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].title, "One");
        assert_eq!(results[1].title, "Two");
        assert_eq!(results[2].title, "Three");
    }

    #[test]
    fn test_parse_duckduckgo_results_with_redirect_url() {
        let html = r#"
            <div class="result__body">
                <a class="result__a" href="https://duckduckgo.com/l/?uddg=https%3A%2F%2Freal-site.com%2Farticle&rut=xyz">Redirected Title</a>
                <div class="result__snippet">A result with redirect URL</div>
            </div>
        "#;
        let results = parse_duckduckgo_results(html);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Redirected Title");
        assert_eq!(results[0].url, "https://real-site.com/article");
    }

    #[tokio::test]
    async fn test_execute_missing_query() {
        let tool = WebSearchTool::new().unwrap();
        let result = tool.execute(HashMap::new()).await.unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("query"));
    }

    #[tokio::test]
    async fn test_execute_empty_query() {
        let tool = WebSearchTool::new().unwrap();
        let result = tool
            .execute(HashMap::from([(
                "query".to_string(),
                Value::String("".to_string()),
            )]))
            .await
            .unwrap();
        assert!(!result.success);
    }
}
