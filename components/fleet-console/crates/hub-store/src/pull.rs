//! One pull of one node manager: `GET /v1/projects` and
//! `GET /v1/system`, with that node's bearer token. Plain HTTP on
//! the private LAN; anything else is a typed reason string.

use std::path::Path;
use std::time::Duration;

use catalog_types::{HubNode, NodeFacts, NodeReport};
use serde::de::DeserializeOwned;

/// Pull a node's project report and system facts.
pub fn pull(node: &HubNode, timeout: Duration) -> Result<(NodeReport, NodeFacts), String> {
    let token = match &node.token_file {
        Some(path) => Some(token(path)?),
        None => None,
    };
    let base = node.url.trim_end_matches('/');
    let report = get_json(&format!("{base}/v1/projects"), token.as_deref(), timeout)?;
    let facts = get_json(&format!("{base}/v1/system"), token.as_deref(), timeout)?;
    Ok((report, facts))
}

/// The bearer token in a token file: its first line, trimmed.
fn token(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read token file {}: {e}", path.display()))?;
    Ok(text.lines().next().unwrap_or("").trim().to_string())
}

/// `GET url` and parse the JSON body. Offline hosts, refusals,
/// timeouts, HTTP errors, and wrong shapes all come back as the
/// reason, never a panic.
fn get_json<T: DeserializeOwned>(
    url: &str,
    token: Option<&str>,
    timeout: Duration,
) -> Result<T, String> {
    let agent = ureq::AgentBuilder::new().timeout(timeout).build();
    let mut request = agent.get(url);
    if let Some(token) = token {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    let response = request.call().map_err(|e| match e {
        ureq::Error::Status(code, _) => format!("{url}: HTTP {code}"),
        // ureq's transport error already names the URL.
        ureq::Error::Transport(t) => t.to_string(),
    })?;
    let body = response
        .into_string()
        .map_err(|e| format!("{url}: cannot read answer: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("{url}: unexpected answer: {e}"))
}
