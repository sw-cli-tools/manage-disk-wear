//! `GET /api/terminal?node=NAME&...`: a terminal on any node,
//! relayed through the hub so the browser only ever talks to the
//! hub. The browser's first message must be
//! `{"type":"auth","token":"..."}`; after that every frame passes
//! through unchanged, to and from the node's `/v1/terminal`.

use std::time::Duration;

use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{RawQuery, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use catalog_types::HubNode;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message as NodeMessage;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

use crate::routes::Hub;

/// The hub's connection to a node's terminal.
type NodeSocket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// How long a browser has to send its token.
const AUTH_WAIT: Duration = Duration::from_secs(10);

/// `GET /api/terminal`: refuse other origins and unknown nodes,
/// then upgrade. Every query field but `node` goes to the node.
pub async fn open(
    State(hub): State<Hub>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    if !pty_serve::same_origin(&headers) {
        return (
            StatusCode::FORBIDDEN,
            "cross-origin terminal request refused",
        )
            .into_response();
    }
    let query = query.unwrap_or_default();
    let fields = || query.split('&').filter(|field| !field.is_empty());
    let name = fields().find_map(|field| field.strip_prefix("node="));
    let Some(node) = name.and_then(|n| hub.nodes.iter().find(|node| node.name == n)) else {
        return (StatusCode::NOT_FOUND, "no such node on this hub").into_response();
    };
    let node = node.clone();
    let forwarded: Vec<&str> = fields().filter(|f| !f.starts_with("node=")).collect();
    let forwarded = forwarded.join("&");
    match upgrade {
        Ok(upgrade) => upgrade.on_upgrade(move |socket| relay(socket, hub, node, forwarded)),
        Err(rejection) => rejection.into_response(),
    }
}

/// Check the token, reach the node, then pass frames through.
/// Any failure is told to the browser as an `error` message.
async fn relay(mut socket: WebSocket, hub: Hub, node: HubNode, query: String) {
    let reached = match authorized(&mut socket, &hub).await {
        true => upstream(&node, &query).await,
        false => Err("missing or wrong token".to_string()),
    };
    match reached {
        Ok(node_socket) => pipe(&mut socket, node_socket).await,
        Err(message) => {
            let said = json!({ "type": "error", "message": message }).to_string();
            let _ = socket.send(Message::Text(said.into())).await;
        }
    }
    let _ = socket.send(Message::Close(None)).await;
}

/// Whether the browser's first message carries this hub's token.
async fn authorized(socket: &mut WebSocket, hub: &Hub) -> bool {
    let first = tokio::time::timeout(AUTH_WAIT, socket.recv()).await;
    let Ok(Some(Ok(Message::Text(text)))) = first else {
        return false;
    };
    let Ok(said) = serde_json::from_str::<Value>(text.as_str()) else {
        return false;
    };
    said["type"] == "auth" && (hub.token_ok)(said["token"].as_str().unwrap_or(""))
}

/// Open the node's `/v1/terminal` with that node's token.
async fn upstream(node: &HubNode, query: &str) -> Result<NodeSocket, String> {
    let base = node.url.trim_end_matches('/');
    let (scheme, address, tls) = match (base.strip_prefix("http://"), base.strip_prefix("https://"))
    {
        (Some(address), _) => ("ws", address, None),
        (_, Some(address)) => {
            let trust = fleet_tls::client::config(node.ca_file.as_deref())?;
            (
                "wss",
                address,
                Some(tokio_tungstenite::Connector::Rustls(trust)),
            )
        }
        _ => {
            return Err(format!(
                "{}: node url must start with http:// or https://",
                node.name
            ));
        }
    };
    let mut request = format!("{scheme}://{address}/v1/terminal?{query}")
        .into_client_request()
        .map_err(|e| format!("{}: {e}", node.name))?;
    if let Some(token) = hub_store::pull::token_of(node)? {
        let value = format!("Bearer {token}")
            .parse()
            .map_err(|_| format!("{}: its token cannot be sent in a header", node.name))?;
        request.headers_mut().insert(header::AUTHORIZATION, value);
    }
    match tokio_tungstenite::connect_async_tls_with_config(request, None, false, tls).await {
        Ok((node_socket, _)) => Ok(node_socket),
        Err(tokio_tungstenite::tungstenite::Error::Http(refusal)) => {
            // A node manager explains a refusal as {"error": "..."}.
            let body = refusal.body().as_deref().unwrap_or_default();
            let reason = serde_json::from_slice::<Value>(body)
                .ok()
                .and_then(|v| v["error"].as_str().map(String::from))
                .unwrap_or_else(|| format!("HTTP {}", refusal.status().as_u16()));
            Err(format!("{}: {reason}", node.name))
        }
        Err(e) => Err(format!("{}: {e}", node.name)),
    }
}

/// Pass frames both ways until either side ends.
async fn pipe(browser: &mut WebSocket, mut node: NodeSocket) {
    loop {
        let sent = tokio::select! {
            from_node = node.next() => match from_node {
                Some(Ok(NodeMessage::Binary(bytes))) => browser.send(Message::Binary(bytes)).await.is_ok(),
                Some(Ok(NodeMessage::Text(text))) => browser.send(Message::Text(text.as_str().into())).await.is_ok(),
                Some(Ok(NodeMessage::Close(_))) | Some(Err(_)) | None => false,
                Some(Ok(_)) => true,
            },
            from_browser = browser.recv() => match from_browser {
                Some(Ok(Message::Binary(bytes))) => node.send(NodeMessage::Binary(bytes)).await.is_ok(),
                Some(Ok(Message::Text(text))) => node.send(NodeMessage::Text(text.as_str().into())).await.is_ok(),
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => false,
                Some(Ok(_)) => true,
            },
        };
        if !sent {
            break;
        }
    }
    let _ = node.close(None).await;
}
