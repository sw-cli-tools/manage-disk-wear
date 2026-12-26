//! One pull of one node manager: `GET /v1/projects` and
//! `GET /v1/system`, with that node's bearer token, over HTTP or
//! (for `https://` nodes) TLS that trusts the node's CA file.
//! Every failure is a reason string.

use std::time::Duration;

use catalog_types::{HubNode, NodeFacts, NodeReport};
use serde::de::DeserializeOwned;

/// Pull a node's project report and system facts.
pub fn pull(node: &HubNode, timeout: Duration) -> Result<(NodeReport, NodeFacts), String> {
    let parse = |path: &str| -> Result<String, String> { fetch(node, path, timeout) };
    let report = parse("/v1/projects")?;
    let facts = parse("/v1/system")?;
    Ok((shaped(node, &report)?, shaped(node, &facts)?))
}

/// Parse a node's JSON answer into the expected shape.
fn shaped<T: DeserializeOwned>(node: &HubNode, body: &str) -> Result<T, String> {
    serde_json::from_str(body).map_err(|e| format!("{}: unexpected answer: {e}", node.url))
}

/// The bearer token a node expects, from its token file: the
/// first line, trimmed. `None` for a node without one.
pub fn token_of(node: &HubNode) -> Result<Option<String>, String> {
    let Some(path) = &node.token_file else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read token file {}: {e}", path.display()))?;
    Ok(Some(text.lines().next().unwrap_or("").trim().to_string()))
}

/// `GET` one path of a node manager and return the body. Offline
/// hosts, refusals, timeouts, and HTTP errors all come back as
/// the reason, never a panic.
pub fn fetch(node: &HubNode, path: &str, timeout: Duration) -> Result<String, String> {
    let url = format!("{}{path}", node.url.trim_end_matches('/'));
    let mut agent = ureq::AgentBuilder::new().timeout(timeout);
    if url.starts_with("https://") {
        agent = agent.tls_config(fleet_tls::client::config(node.ca_file.as_deref())?);
    }
    let agent = agent.build();
    let mut request = agent.get(&url);
    if let Some(token) = token_of(node)? {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    let response = request.call().map_err(|e| match e {
        // A node manager explains a refusal as {"error": "..."}.
        ureq::Error::Status(code, refusal) => {
            let said = refusal.into_string().unwrap_or_default();
            let reason = serde_json::from_str::<serde_json::Value>(&said)
                .ok()
                .and_then(|v| v["error"].as_str().map(|why| format!(": {why}")))
                .unwrap_or_default();
            format!("{url}: HTTP {code}{reason}")
        }
        // ureq's transport error already names the URL.
        ureq::Error::Transport(t) => t.to_string(),
    })?;
    response
        .into_string()
        .map_err(|e| format!("{url}: cannot read answer: {e}"))
}
