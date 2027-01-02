//! `fleetctl sessions` and `fleetctl declare`: the session
//! catalog of this node on the command line.

use std::path::Path;

use catalog_types::SessionList;

use crate::declare::Declaration;
use crate::list::Tmux;

/// `fleetctl sessions`: print this node's tmux sessions and
/// their agents as `format` (`human`, `toml` or `json`). Exit 0:
/// printed; 2: the configuration did not load.
pub fn run_sessions(config: &Path, format: &str) -> i32 {
    let config = match catalog_types::config::load(config) {
        Ok(config) => config,
        Err(why) => {
            eprintln!("fleetctl: {why}");
            return 2;
        }
    };
    let list = SessionList {
        terminals: config.terminal.enabled,
        ..crate::list::list(&Tmux::of(&config.terminal))
    };
    let text = match format {
        "json" => serde_json::to_string_pretty(&list).map_err(|e| e.to_string()),
        "toml" => toml::to_string(&list).map_err(|e| e.to_string()),
        _ => Ok(table(&list)),
    };
    match text {
        Ok(text) => {
            println!("{}", text.trim_end());
            0
        }
        Err(why) => {
            eprintln!("fleetctl: cannot print the sessions: {why}");
            2
        }
    }
}

/// The human table: one row per session; what is not known is
/// printed as "unknown".
pub fn table(list: &SessionList) -> String {
    if !list.tmux {
        return "tmux cannot be run on this node: no sessions to list".to_string();
    }
    if list.sessions.is_empty() {
        return "no tmux sessions".to_string();
    }
    let or_unknown = |value: &Option<String>| value.clone().unwrap_or_else(|| "unknown".into());
    let head = [
        "SESSION",
        "AGENT",
        "MODEL",
        "PROVIDER",
        "RUNS ON",
        "SOURCE",
        "COMMAND",
        "DIRECTORY",
    ];
    let mut rows = vec![head.map(String::from)];
    for session in &list.sessions {
        let agent = session.agent.clone().unwrap_or_default();
        let source = match &session.agent {
            Some(agent) if agent.declared => "declared",
            Some(_) => "detected",
            None => "-",
        };
        rows.push([
            session.name.clone(),
            or_unknown(&agent.cli),
            or_unknown(&agent.model),
            or_unknown(&agent.provider),
            or_unknown(&agent.runs_on),
            source.to_string(),
            or_unknown(&session.command),
            or_unknown(&session.cwd),
        ]);
    }
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max();
    let widths: Vec<usize> = (0..head.len()).map(|c| width(c).unwrap_or(0)).collect();
    let line = |row: &[String; 8]| {
        let cells: Vec<String> = row
            .iter()
            .zip(&widths)
            .map(|(cell, width)| format!("{cell:<width$}"))
            .collect();
        cells.join("  ").trim_end().to_string()
    };
    rows.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// `fleetctl declare`: record what a session runs; without a
/// session name, the tmux session this command runs in. Exit 0:
/// stored; 2: refused.
pub fn run_declare(config: &Path, session: Option<&str>, declaration: &Declaration) -> i32 {
    let stored = catalog_types::config::load(config)
        .map_err(|why| why.to_string())
        .and_then(|config| {
            let tmux = Tmux::of(&config.terminal);
            let session = match session {
                Some(name) => name.to_string(),
                None => crate::declare::current(&tmux)?,
            };
            crate::declare::apply(&tmux, &session, declaration).map(|()| session)
        });
    match stored {
        Ok(session) => {
            println!("declared for tmux session {session}");
            0
        }
        Err(why) => {
            eprintln!("fleetctl: {why}");
            2
        }
    }
}
