//! A node's status with the indicators of the moment added.

use catalog_types::{HostFacts, Indicator, Level, NodeStatus};
use gpu_facts::GpuFacts;
use model_serve::status::ServerStatus;
use node_status::rules::Rules;

/// The node as it is now. Each part is optional: what was not
/// looked at adds no indicator.
#[derive(Debug, Clone, Default)]
pub struct Now<'a> {
    pub host: Option<&'a HostFacts>,
    pub gpu: Option<&'a GpuFacts>,
    pub servers: &'a [ServerStatus],
    /// The TLS certificate's last valid second, or why it is not
    /// known; `None` without TLS.
    pub cert_not_after: Option<&'a Result<i64, String>>,
    pub now_unix: i64,
}

/// `status` with the indicators of `now` added: stamped with the
/// status's own time, given their advice, sorted worst first
/// with the rest, and counted.
pub fn with(mut status: NodeStatus, now: &Now, rules: &Rules) -> NodeStatus {
    let mut extra: Vec<Indicator> = Vec::new();
    extra.extend(
        now.host
            .iter()
            .flat_map(|h| crate::host::indicators(h, rules)),
    );
    extra.extend(
        now.gpu
            .iter()
            .flat_map(|g| crate::gpu::indicators(g, rules)),
    );
    extra.extend(crate::servers::indicators(now.servers));
    extra.extend(crate::cert::indicator(
        now.cert_not_after,
        now.now_unix,
        rules,
    ));
    for indicator in &mut extra {
        indicator.measured_at = Some(status.generated_at.clone());
        let advice = node_status::report::advice(&indicator.id, indicator.level);
        indicator.advice = advice.map(str::to_string);
    }
    status.indicators.extend(extra);
    let rank = |level: Level| match level {
        Level::Red => 0,
        Level::Yellow => 1,
        Level::Green => 2,
        Level::Gray => 3,
    };
    status.indicators.sort_by_key(|i| rank(i.level));
    let count = |level: Level| {
        status
            .indicators
            .iter()
            .filter(|i| i.level == level)
            .count() as u32
    };
    (status.red, status.yellow) = (count(Level::Red), count(Level::Yellow));
    (status.green, status.gray) = (count(Level::Green), count(Level::Gray));
    let levels = status.indicators.iter().map(|i| i.level);
    status.worst = levels.max().unwrap_or(Level::Gray);
    status
}
