//! Access rules. Every request must carry the configured bearer
//! token; a server with no token configured is only allowed to
//! listen on a loopback address.

use std::net::SocketAddr;
use std::path::Path;

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::state::AppState;

/// Read the token file: its first line, trimmed. An empty or
/// short token is refused so a blank file cannot open the API.
pub fn load_token(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read token file {}: {e}", path.display()))?;
    let token = text.lines().next().unwrap_or("").trim();
    if token.len() < 16 {
        return Err(format!(
            "token in {} is shorter than 16 characters",
            path.display()
        ));
    }
    Ok(token.to_string())
}

/// Whether the server may listen on `addr`: any address with a
/// token, loopback only without one.
pub fn bind_allowed(addr: &SocketAddr, has_token: bool) -> Result<(), String> {
    if has_token || addr.ip().is_loopback() {
        return Ok(());
    }
    Err(format!(
        "refusing to listen on {addr} without a token: set [serve] token_file, or bind a loopback address"
    ))
}

/// Whether an `Authorization` header value carries `token`.
/// Compares every byte so timing does not reveal a prefix match.
pub fn token_matches(header_value: Option<&str>, token: &str) -> bool {
    let Some(given) = header_value.and_then(|v| v.strip_prefix("Bearer ")) else {
        return false;
    };
    let (given, token) = (given.as_bytes(), token.as_bytes());
    let diff = given
        .iter()
        .zip(token)
        .fold(given.len() ^ token.len(), |acc, (a, b)| {
            acc | usize::from(a ^ b)
        });
    diff == 0
}

/// Middleware: answer 401 unless the request carries the token.
pub async fn require_token(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    if let Some(token) = &state.token {
        let given = request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok());
        if !token_matches(given, token) {
            let body = axum::Json(serde_json::json!({ "error": "missing or wrong bearer token" }));
            return (StatusCode::UNAUTHORIZED, body).into_response();
        }
    }
    next.run(request).await
}
