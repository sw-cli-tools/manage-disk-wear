//! One terminal over one WebSocket: start the program, say
//! `hello`, then carry bytes both ways until either side ends.

use std::path::PathBuf;

use axum::extract::ws::{Message, WebSocket};
use serde_json::{Value, json};

use crate::command::{Launch, Settings, plan, tmux_available};
use crate::pty::{Pty, size, spawn};

/// What the client asked to open.
#[derive(Debug, Clone)]
pub struct Open {
    /// The tmux session to attach; `None` names it after `cwd`.
    pub session: Option<String>,
    /// Where a new session starts.
    pub cwd: PathBuf,
    /// Terminal width in columns.
    pub cols: u16,
    /// Terminal height in rows.
    pub rows: u16,
}

/// Serve one terminal on an upgraded socket. Failures to start
/// are told to the client as an `error` message.
pub async fn run(mut socket: WebSocket, settings: Settings, open: Open) {
    let (cols, rows) = (open.cols, open.rows);
    let started = tokio::task::spawn_blocking(move || {
        let tmux_ok = tmux_available(&settings);
        let launch = plan(&settings, tmux_ok, open.session.as_deref(), &open.cwd)?;
        spawn(&launch, cols, rows).map(|pty| (launch, pty))
    })
    .await
    .unwrap_or_else(|_| Err("terminal start was interrupted".to_string()));
    match started {
        Ok((launch, pty)) => {
            say(&mut socket, hello(&launch)).await;
            bridge(&mut socket, pty).await;
        }
        Err(message) => say(&mut socket, json!({ "type": "error", "message": message })).await,
    }
    let _ = socket.send(Message::Close(None)).await;
}

/// The first message of a terminal: what was started.
fn hello(launch: &Launch) -> Value {
    json!({
        "type": "hello",
        "session": launch.session,
        "persistent": launch.persistent,
        "cwd": launch.cwd,
    })
}

/// Carry bytes until the program ends or the client leaves, then
/// end the program on this PTY. For tmux that is the client only:
/// the session and everything in it keep running.
async fn bridge(socket: &mut WebSocket, mut pty: Pty) {
    loop {
        tokio::select! {
            chunk = pty.output.recv() => match chunk {
                Some(bytes) => {
                    if socket.send(Message::Binary(bytes.into())).await.is_err() {
                        break;
                    }
                }
                None => {
                    say(socket, json!({ "type": "exit" })).await;
                    break;
                }
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    if pty.input.send(bytes.to_vec()).is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(text))) => {
                    if let Some((cols, rows)) = resize_request(text.as_str()) {
                        let _ = pty.master.resize(size(cols, rows));
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
    let _ = pty.child.kill();
    let mut child = pty.child;
    // Reap the child off the async runtime.
    std::thread::spawn(move || drop(child.wait()));
}

/// The size in a `{"type":"resize","cols":N,"rows":N}` message.
pub fn resize_request(text: &str) -> Option<(u16, u16)> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value.get("type")?.as_str()? != "resize" {
        return None;
    }
    let side = |key: &str| u16::try_from(value.get(key)?.as_u64()?).ok();
    Some((side("cols")?, side("rows")?))
}

/// Send one JSON control message; a closed socket is not an error.
async fn say(socket: &mut WebSocket, value: Value) {
    let _ = socket.send(Message::Text(value.to_string().into())).await;
}
