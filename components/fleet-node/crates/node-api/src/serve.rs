//! `fleetctl serve`: load the configuration, apply the bind
//! rules, then serve the API while a background task rescans the
//! node on an interval. Stops cleanly on Ctrl-C.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use catalog_types::NodeConfig;
use tokio::net::TcpListener;

use crate::state::{AppState, Tools, current, gather, publish, restore};

/// Run the node manager until interrupted. Exit 0: stopped
/// cleanly; 1: the server failed while running; 2: the
/// configuration, token, or bind address was refused.
pub fn run(config: &Path, tools: Tools) -> i32 {
    let (config, state, addr) = match prepare(config) {
        Ok(ready) => ready,
        Err(why) => {
            eprintln!("fleetctl: {why}");
            return 2;
        }
    };
    let tls = match tls(&config, &addr) {
        Ok(tls) => tls,
        Err(why) => {
            eprintln!("fleetctl: {why}");
            return 2;
        }
    };
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("fleetctl: cannot start async runtime: {e}");
            return 1;
        }
    };
    let served = runtime.block_on(async {
        let listener = TcpListener::bind(addr)
            .await
            .map_err(|e| format!("cannot listen on {addr}: {e}"))?;
        let scheme = if tls.is_some() { "https" } else { "http" };
        let console = match config.hub.enabled {
            true => format!(" and the fleet console at {scheme}://{addr}/"),
            false => String::new(),
        };
        eprintln!(
            "fleetctl: node {} serving {scheme}://{addr}/v1/{console}",
            config.node.name
        );
        serve_on(listener, config, tools, state, tls).await
    });
    served.map_or_else(
        |why| {
            eprintln!("fleetctl: {why}");
            1
        },
        |()| 0,
    )
}

/// Load configuration and token, and check the bind address.
pub fn prepare(config: &Path) -> Result<(NodeConfig, AppState, SocketAddr), String> {
    let config = catalog_types::config::load(config).map_err(|e| e.to_string())?;
    let addr: SocketAddr = config
        .serve
        .bind
        .parse()
        .map_err(|e| format!("[serve] bind = {:?} is not ip:port: {e}", config.serve.bind))?;
    let token = match &config.serve.token_file {
        Some(path) => Some(crate::auth::load_token(path)?),
        None => None,
    };
    crate::auth::bind_allowed(&addr, token.is_some())?;
    let models_config = config
        .models
        .as_ref()
        .map(|m| model_inventory::config::load(&m.config))
        .transpose()?;
    // Model servers run on the tmux server the terminals use, so
    // each server's console is an ordinary terminal session.
    let servers = model_serve::Servers::of(
        models_config.as_ref(),
        model_serve::Tmux {
            program: config
                .terminal
                .tmux
                .clone()
                .unwrap_or_else(|| "tmux".into()),
            socket: config.terminal.tmux_socket.clone(),
        },
    );
    let models = models_api::Models::new(models_config);
    let thresholds = config.status.as_ref().and_then(|s| s.thresholds.as_deref());
    let rules = Arc::new(node_status::rules::load(thresholds)?);
    let state = AppState {
        rules,
        cert_not_after: config
            .serve
            .tls_cert
            .as_deref()
            .map(fleet_tls::server::not_after),
        models,
        servers,
        node: Arc::from(config.node.name.as_str()),
        token: token.map(Arc::from),
        snapshot: Arc::default(),
        terminal: Arc::new(pty_serve::Settings {
            enabled: config.terminal.enabled,
            tmux: config
                .terminal
                .tmux
                .clone()
                .unwrap_or_else(|| "tmux".into()),
            tmux_socket: config.terminal.tmux_socket.clone(),
            shell: config.terminal.shell.clone().unwrap_or_else(|| {
                std::env::var_os("SHELL").map_or_else(|| "/bin/sh".into(), Into::into)
            }),
        }),
        audit_log: Arc::new(config.clean.audit_log.clone()),
        remote_clean: config.clean.remote,
        rescan: Arc::default(),
        update: self_update::http::Updater::restarting(
            config
                .update
                .as_ref()
                .map(|u| self_update::types::Settings {
                    git: "git".into(),
                    cargo: u.cargo.clone(),
                    repo: u.repo.clone(),
                    install: u.install.clone(),
                }),
            config.update.as_ref().is_some_and(|u| u.remote),
            &config.clean.audit_log.with_file_name("last-update.toml"),
        ),
    };
    Ok((config, state, addr))
}

/// The TLS setup named by `[serve] tls_cert` and `tls_key`, if
/// any. One without the other is refused. Warns when terminals
/// would be served unencrypted beyond this machine.
pub fn tls(
    config: &NodeConfig,
    addr: &SocketAddr,
) -> Result<Option<fleet_tls::server::ServerTls>, String> {
    match (&config.serve.tls_cert, &config.serve.tls_key) {
        (Some(cert), Some(key)) => fleet_tls::server::config(cert, key).map(Some),
        (None, None) => {
            if config.terminal.enabled && !addr.ip().is_loopback() {
                eprintln!(
                    "fleetctl: warning: terminals are enabled without TLS on {addr}: keystrokes and the token cross the network in clear text; set [serve] tls_cert and tls_key (see fleetctl tls --help)"
                );
            }
            Ok(None)
        }
        _ => Err("[serve] tls_cert and tls_key must be set together".to_string()),
    }
}

/// Serve on an already bound listener until Ctrl-C, over TLS
/// when a TLS setup is given.
pub async fn serve_on(
    listener: TcpListener,
    config: NodeConfig,
    tools: Tools,
    state: AppState,
    tls: Option<fleet_tls::server::ServerTls>,
) -> Result<(), String> {
    let hub = config.hub.enabled.then(|| {
        let (fleet, problems) = hub_store::poll::open(&config.node.name, &config.hub);
        problems.iter().for_each(|p| eprintln!("fleetctl: {p}"));
        let token = state.token.clone();
        hub_api::Hub {
            fleet,
            rules: state.rules.clone(),
            nodes: config.hub.trusted_nodes().into(),
            token_ok: Arc::new(move |given| {
                let header = format!("Bearer {given}");
                token
                    .as_deref()
                    .is_none_or(|token| crate::auth::token_matches(Some(&header), token))
            }),
        }
    });
    let poller = hub
        .clone()
        .map(|hub| tokio::spawn(hub_store::poll::poll(config.hub.clone(), hub.fleet)));
    let refresher = tokio::spawn(refresh(config, tools, state.clone()));
    let stop = async {
        // If the signal cannot be installed, keep serving.
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    let router = crate::routes::router_with_hub(state, hub);
    let served = match tls {
        Some(tls) => match fleet_tls::TlsListener::new(listener, tls) {
            Ok(listener) => {
                axum::serve(listener, router)
                    .with_graceful_shutdown(stop)
                    .await
            }
            Err(e) => Err(e),
        },
        None => {
            axum::serve(listener, router)
                .with_graceful_shutdown(stop)
                .await
        }
    };
    refresher.abort();
    poller.iter().for_each(tokio::task::JoinHandle::abort);
    served.map_err(|e| format!("server stopped: {e}"))
}

/// Rescan the node forever. At start it answers at once with the
/// scan kept by the last run, then within seconds with fresh git
/// state (sizes carried over, marked `measuring`), then with a full
/// scan; after that a full scan every `refresh_secs` (at least one
/// second) after one ends, each kept on disk for the next start.
async fn refresh(config: NodeConfig, tools: Tools, state: AppState) {
    let pause = Duration::from_secs(config.serve.refresh_secs.max(1));
    let history = config.status.as_ref().and_then(|s| s.space_history.clone());
    let history = history.unwrap_or_else(|| "state/space-history.toml".into());
    let kept = history.with_file_name("last-scan.toml");
    let shared = Arc::new((config, tools, kept));
    let job = shared.clone();
    if let Ok(Some(old)) = tokio::task::spawn_blocking(move || restore(&job.2)).await {
        publish(&state, old);
    }
    let (job, earlier) = (shared.clone(), current(&state));
    if let Ok(mut quick) = tokio::task::spawn_blocking(move || gather(&job.0, &job.1, false)).await
    {
        let old = earlier
            .as_ref()
            .map_or(&[][..], |s| &s.report.placements[..]);
        project_scan::scan::carry_sizes(&mut quick.report.placements, old);
        publish(&state, quick);
    }
    loop {
        let job = shared.clone();
        // A scan walks the file system: keep it off the runtime.
        let full = tokio::task::spawn_blocking(move || {
            let snapshot = gather(&job.0, &job.1, true);
            // Losing the kept copy only costs the next start its head start.
            let _ = toml::to_string(&snapshot).map(|text| std::fs::write(&job.2, text));
            snapshot
        });
        if let Ok(snapshot) = full.await {
            publish(&state, snapshot);
        }
        // Until the next scheduled scan, or a cleanup asks sooner.
        tokio::select! {
            () = tokio::time::sleep(pause) => {}
            () = state.rescan.notified() => {}
        }
    }
}
