//! Configured model servers that are not doing their job.

use catalog_types::{Indicator, Level};
use model_serve::status::{ServerStatus, State};
use node_status::judge::measured;

/// One indicator per configured server that is running or should
/// be. A stopped server has none: stopped is a choice.
pub fn indicators(servers: &[ServerStatus]) -> Vec<Indicator> {
    let (id, label) = ("model-server", "Model server");
    let line = |server: &ServerStatus| {
        let why = server.detail.as_deref().unwrap_or("no reason given");
        let (level, text) = match server.state {
            State::Stopped => return None,
            State::Healthy => (Level::Green, "running and answering".to_string()),
            State::Running => (Level::Green, format!("running ({why})")),
            State::Starting => (Level::Green, format!("starting ({why})")),
            // Still running but silent past its start time is
            // attention; a program that ended is action.
            State::Failing if server.pid.is_some() => (
                Level::Yellow,
                format!("not answering past its start time: {why}"),
            ),
            State::Failing => (Level::Red, format!("failing: {why}")),
        };
        let value = f64::from(u8::from(level != Level::Green));
        let mut made = measured(id, label, &server.name, level, value, text);
        made.limits = Some(
            "yellow when it does not answer past its start time, red when its program ended"
                .to_string(),
        );
        Some(made)
    };
    servers.iter().filter_map(line).collect()
}
