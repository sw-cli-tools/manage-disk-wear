//! One pull of one node manager: `GET /v1/projects`,
//! `GET /v1/system`, `GET /v1/sessions` and `GET /v1/status`, with that node's bearer token, over HTTP or
//! (for `https://` nodes) TLS that trusts the node's CA file.
//! Every failure is a reason string.

use std::time::Duration;

use catalog_types::{HubNode, NodeFacts, NodeReport, NodeStatus, SessionList};
use serde::de::DeserializeOwned;

/// What one pull of a node brings back: its project report, its
/// system facts, and its sessions and status indicators (each
/// `None` from a node manager too old to serve them, or whose
/// answer does not parse).
pub type Pulled = (
    NodeReport,
    NodeFacts,
    Option<SessionList>,
    Option<NodeStatus>,
);

/// Pull a node's project report, system facts and sessions.
pub fn pull(node: &HubNode, timeout: Duration) -> Result<Pulled, String> {
    let parse = |path: &str| -> Result<String, String> { fetch(node, path, timeout) };
    let report = parse("/v1/projects")?;
    let facts = parse("/v1/system")?;
    let sessions = parse("/v1/sessions")
        .ok()
        .and_then(|body| serde_json::from_str(&body).ok());
    let status = parse("/v1/status")
        .ok()
        .and_then(|body| serde_json::from_str(&body).ok());
    Ok((
        shaped(node, &report)?,
        shaped(node, &facts)?,
        sessions,
        status,
    ))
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
    send(node, path, None, timeout)
}

/// `GET` a path of a node manager, or `POST` a JSON body to it,
/// and return the answer's body or the reason it failed.
pub fn send(
    node: &HubNode,
    path: &str,
    json: Option<&str>,
    timeout: Duration,
) -> Result<String, String> {
    let url = format!("{}{path}", node.url.trim_end_matches('/'));
    let mut agent = ureq::AgentBuilder::new().timeout(timeout);
    if url.starts_with("https://") {
        agent = agent.tls_config(fleet_tls::client::config(node.ca_file.as_deref())?);
    }
    let agent = agent.build();
    let mut request = match json {
        Some(_) => agent.post(&url).set("Content-Type", "application/json"),
        None => agent.get(&url),
    };
    if let Some(token) = token_of(node)? {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    let answered = match json {
        Some(body) => request.send_string(body),
        None => request.call(),
    };
    let response = answered.map_err(|e| match e {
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
