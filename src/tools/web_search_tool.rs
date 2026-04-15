//! Web search via Brave Search API or SerpAPI (optional keys from environment).
//!
//! Set `BRAVE_SEARCH_API_KEY` and/or `SERPAPI_API_KEY`. When at least one is set,
//! [`WebSearchTool::from_env`] enables live search. SerpAPI is preferred when both are set.

use adk_rust::{AdkError, Result, Tool, ToolContext};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

/// Web search using Brave or SerpAPI.
pub struct WebSearchTool {
    enabled: bool,
}

impl WebSearchTool {
    pub fn new() -> Self {
        Self { enabled: false }
    }

    pub fn with_enabled(enabled: bool) -> Self {
        Self { enabled }
    }

    /// Enable search when `SERPAPI_API_KEY` or `BRAVE_SEARCH_API_KEY` is non-empty.
    pub fn from_env() -> Self {
        let serp = std::env::var("SERPAPI_API_KEY").map(|s| !s.trim().is_empty()).unwrap_or(false);
        let brave =
            std::env::var("BRAVE_SEARCH_API_KEY").map(|s| !s.trim().is_empty()).unwrap_or(false);
        Self {
            enabled: serp || brave,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl Default for WebSearchTool {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for WebSearchTool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebSearchTool")
            .field("enabled", &self.enabled)
            .finish()
    }
}

async fn search_serpapi(client: &reqwest::Client, query: &str, max: usize) -> Result<Vec<SearchResult>> {
    let key = std::env::var("SERPAPI_API_KEY").map_err(|_| {
        AdkError::Tool("SERPAPI_API_KEY is not set".to_string())
    })?;
    let mut url = reqwest::Url::parse("https://serpapi.com/search.json")
        .map_err(|e| AdkError::Tool(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("q", query)
        .append_pair("api_key", &key)
        .append_pair("engine", "google")
        .append_pair("num", &max.min(20).to_string());
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| AdkError::Tool(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(AdkError::Tool(format!("SerpAPI HTTP {}", resp.status())));
    }
    let body: Value = resp.json().await.map_err(|e| AdkError::Tool(e.to_string()))?;
    let organic = body
        .get("organic_results")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for item in organic.into_iter().take(max) {
        let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let link = item.get("link").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let snippet = item
            .get("snippet")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !link.is_empty() {
            out.push(SearchResult::new(title, link, snippet));
        }
    }
    Ok(out)
}

async fn search_brave(client: &reqwest::Client, query: &str, max: usize) -> Result<Vec<SearchResult>> {
    let key = std::env::var("BRAVE_SEARCH_API_KEY").map_err(|_| {
        AdkError::Tool("BRAVE_SEARCH_API_KEY is not set".to_string())
    })?;
    let mut url = reqwest::Url::parse("https://api.search.brave.com/res/v1/web/search")
        .map_err(|e| AdkError::Tool(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("q", query)
        .append_pair("count", &max.min(20).to_string());
    let resp = client
        .get(url)
        .header("Accept", "application/json")
        .header("X-Subscription-Token", key)
        .send()
        .await
        .map_err(|e| AdkError::Tool(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(AdkError::Tool(format!("Brave Search HTTP {}", resp.status())));
    }
    let body: Value = resp.json().await.map_err(|e| AdkError::Tool(e.to_string()))?;
    let results = body
        .pointer("/web/results")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for item in results.into_iter().take(max) {
        let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let snippet = item
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !url.is_empty() {
            out.push(SearchResult::new(title, url, snippet));
        }
    }
    Ok(out)
}

#[async_trait]
impl Tool for WebSearchTool {
    fn name(&self) -> &str {
        "web_search"
    }

    fn description(&self) -> &str {
        "Search the web via SerpAPI (SERPAPI_API_KEY) or Brave Search (BRAVE_SEARCH_API_KEY). Disabled when no key is set."
    }

    fn parameters_schema(&self) -> Option<Value> {
        Some(json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "The search query"
                },
                "max_results": {
                    "type": "integer",
                    "description": "Maximum number of results to return (default: 5)"
                }
            },
            "required": ["query"]
        }))
    }

    async fn execute(&self, _ctx: Arc<dyn ToolContext>, args: Value) -> Result<Value> {
        #[derive(Deserialize)]
        struct Args {
            query: String,
            #[serde(default = "default_max_results")]
            max_results: usize,
        }

        fn default_max_results() -> usize {
            5
        }

        let args: Args = serde_json::from_value(args)
            .map_err(|e| AdkError::Tool(format!("Invalid arguments: {}", e)))?;

        tracing::info!(
            query = %args.query,
            max_results = args.max_results,
            enabled = self.enabled,
            "Web search requested"
        );

        if !self.enabled {
            return Ok(json!({
                "success": false,
                "message": "Web search is disabled. Set SERPAPI_API_KEY or BRAVE_SEARCH_API_KEY to enable.",
                "query": args.query,
                "max_results": args.max_results,
                "results": [],
            }));
        }

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| AdkError::Tool(e.to_string()))?;

        let results: Vec<SearchResult> = if std::env::var("SERPAPI_API_KEY")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
        {
            search_serpapi(&client, &args.query, args.max_results).await?
        } else if std::env::var("BRAVE_SEARCH_API_KEY")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
        {
            search_brave(&client, &args.query, args.max_results).await?
        } else {
            return Ok(json!({
                "success": false,
                "message": "No search API key found at runtime.",
                "query": args.query,
                "max_results": args.max_results,
                "results": [],
            }));
        };

        let json_results: Vec<Value> = results.iter().map(SearchResult::to_json).collect();

        Ok(json!({
            "success": true,
            "message": "Search completed",
            "query": args.query,
            "max_results": args.max_results,
            "results": json_results,
        }))
    }
}

/// Represents a search result.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

impl SearchResult {
    pub fn new(title: impl Into<String>, url: impl Into<String>, snippet: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            url: url.into(),
            snippet: snippet.into(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "title": self.title,
            "url": self.url,
            "snippet": self.snippet
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_web_search_tool_name() {
        let tool = WebSearchTool::new();
        assert_eq!(tool.name(), "web_search");
    }

    #[test]
    fn test_search_result_to_json() {
        let result = SearchResult::new("T", "https://example.com", "S");
        let j = result.to_json();
        assert_eq!(j["title"], "T");
        assert_eq!(j["url"], "https://example.com");
        assert_eq!(j["snippet"], "S");
    }
}
