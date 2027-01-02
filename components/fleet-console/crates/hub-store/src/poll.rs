//! Pull every node once (`poll_once`), and the loop that repeats
//! it. An offline node costs one timeout and is not an error.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use catalog_types::HubSection;

use crate::store::Fleet;

/// How long one node may take to answer one request.
const PULL_TIMEOUT: Duration = Duration::from_secs(5);

/// When each node's cache file was last written in this process.
pub type Written = HashMap<String, Instant>;

/// A fleet for this hub configuration, seeded from its cache.
/// Returns the problems met reading the cache. Pulls are recorded in
/// `history.sqlite3` (`history_file`, by default beside the cache
/// directory; HIS-1).
pub fn open(hub_name: &str, config: &HubSection) -> (Fleet, Vec<String>) {
    let (cached, mut problems) = crate::cache::load_all(&config.cache_dir);
    let fleet = Fleet::new(hub_name, &config.nodes, cached);
    // The history sits beside the cache directory, not in it.
    let file = config
        .history_file
        .clone()
        .unwrap_or_else(|| config.cache_dir.with_file_name("history.sqlite3"));
    match hub_history::Recorder::open(&file) {
        Ok(history) => (fleet.with_history(history), problems),
        Err(why) => {
            problems.push(why);
            (fleet, problems)
        }
    }
}

/// Pull every configured node once and record the results. A
/// node that answered has its cache file rewritten only if this
/// process has not written it within `cache_write_secs`. Returns
/// the cache problems; an offline node is not one.
pub fn poll_once(config: &HubSection, fleet: &Fleet, written: &mut Written) -> Vec<String> {
    let mut problems = Vec::new();
    for node in &config.trusted_nodes() {
        let pulled = crate::pull::pull(node, PULL_TIMEOUT);
        let answered = pulled.is_ok();
        let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        let Some(view) = fleet.record(&node.name, pulled, &now) else {
            continue;
        };
        let due = written
            .get(&node.name)
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(config.cache_write_secs));
        if answered && due {
            match crate::cache::save(&config.cache_dir, &view) {
                Ok(()) => drop(written.insert(node.name.clone(), Instant::now())),
                Err(why) => problems.push(why),
            }
        }
    }
    problems
}

/// Poll forever: once at start, then every `poll_secs` (at least
/// one second). Pulls block on the network, so each pass runs off
/// the async runtime. Cache problems go to stderr.
pub async fn poll(config: HubSection, fleet: Fleet) {
    let pause = Duration::from_secs(config.poll_secs.max(1));
    let mut written = Written::new();
    loop {
        let (config_pass, fleet_pass) = (config.clone(), fleet.clone());
        let pass = tokio::task::spawn_blocking(move || {
            let problems = poll_once(&config_pass, &fleet_pass, &mut written);
            (written, problems)
        });
        match pass.await {
            Ok((back, problems)) => {
                written = back;
                problems.iter().for_each(|p| eprintln!("fleetctl: {p}"));
            }
            Err(_) => written = Written::new(),
        }
        tokio::time::sleep(pause).await;
    }
}
