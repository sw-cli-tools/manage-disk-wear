//! The hub against canned node managers on loopback sockets: no
//! real nodes. Every test gets its own temp directory.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use catalog_types::{HubNode, HubSection, NodeView};
use hub_store::cache::{file_for, load_all, save};
use hub_store::poll::{Written, open, poll_once};

const TOKEN: &str = "0123456789abcdef-hub-token";

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hub-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

/// A canned node manager for node `name`. It answers the two
/// data endpoints, demands `token` when one is given, and stops
/// answering usefully while `broken` is set. Returns its URL.
fn node_manager(
    name: &'static str,
    token: Option<&'static str>,
    broken: Arc<AtomicBool>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("binds");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buffer = [0u8; 4096];
            let read = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
            let authorized = token.is_none_or(|t| {
                request
                    .to_lowercase()
                    .contains(&format!("authorization: bearer {t}"))
            });
            let (status, body) = if broken.load(Ordering::SeqCst) {
                ("500 Internal Server Error", "{}".to_string())
            } else if !authorized {
                (
                    "401 Unauthorized",
                    "{\"error\":\"wrong bearer token\"}".to_string(),
                )
            } else if request.starts_with("GET /v1/projects ") {
                let body = format!(
                    "{{\"node\":\"{name}\",\"generated_at\":\"2026-12-26T10:00:00+00:00\",\"placements\":[\
                     {{\"project\":\"github.com/o/r\",\"node\":\"{name}\",\"path\":\"/src/r\"}}]}}"
                );
                ("200 OK", body)
            } else if request.starts_with("GET /v1/system ") {
                let body = format!(
                    "{{\"node\":\"{name}\",\"host\":{{\"os\":\"linux\",\"arch\":\"x86_64\"}},\
                     \"filesystems\":[],\"drives\":[]}}"
                );
                ("200 OK", body)
            } else if request.starts_with("GET /v1/sessions ") && name != "old" {
                let body = "{\"tmux\":true,\"terminals\":true,\"sessions\":[{\"name\":\"r\",\"attached\":0,\"windows\":1,\
                     \"cwd\":\"/src/r\",\"agent\":{\"cli\":\"claude\",\"model\":\"fable-5\",\"declared\":true}}]}";
                ("200 OK", body.to_string())
            } else if request.starts_with("GET /v1/status ") && name != "old" {
                let level = if name == "max" { "red" } else { "green" };
                let body = format!(
                    "{{\"node\":\"{name}\",\"generated_at\":\"2026-12-26T10:00:00+00:00\",\"worst\":\"{level}\",\
                     \"red\":{},\"yellow\":0,\"green\":{},\"gray\":0,\"indicators\":[\
                     {{\"id\":\"free-space\",\"subject\":\"/\",\"label\":\"Free space\",\"level\":\"{level}\",\"text\":\"x\"}}]}}",
                    u32::from(level == "red"),
                    u32::from(level == "green"),
                );
                ("200 OK", body)
            } else {
                ("404 Not Found", "{}".to_string())
            };
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    url
}

fn hub(dir: &std::path::Path, nodes: Vec<HubNode>) -> HubSection {
    HubSection {
        enabled: true,
        cache_dir: dir.join("cache"),
        nodes,
        ..HubSection::default()
    }
}

fn node(name: &str, url: &str) -> HubNode {
    HubNode {
        name: name.to_string(),
        url: url.to_string(),
        token_file: None,
        ca_file: None,
    }
}

fn find<'a>(nodes: &'a [NodeView], name: &str) -> &'a NodeView {
    nodes.iter().find(|n| n.name == name).expect("node in view")
}

#[test]
fn pulls_every_node_and_an_unreachable_one_is_offline_not_fatal() {
    let dir = tmp("pull");
    let up = Arc::new(AtomicBool::new(false));
    let config = hub(
        &dir,
        vec![
            node("large12", &node_manager("large12", None, up.clone())),
            node("max", &node_manager("max", None, up)),
            // Nothing listens on port 9 of loopback.
            node("beast48", "http://127.0.0.1:9"),
        ],
    );
    let (fleet, problems) = open("large12", &config);
    assert!(problems.is_empty());
    assert!(poll_once(&config, &fleet, &mut Written::new()).is_empty());

    let view = fleet.view("2026-12-26T10:01:00+00:00");
    assert_eq!(view.hub, "large12");
    let names: Vec<_> = view.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["beast48", "large12", "max"], "name order");
    for name in ["large12", "max"] {
        let node = find(&view.nodes, name);
        assert!(node.online && node.error.is_none() && node.last_seen.is_some());
        assert_eq!(node.report.as_ref().expect("report").placements.len(), 1);
        assert_eq!(node.facts.as_ref().expect("facts").host.os, "linux");
    }
    let down = find(&view.nodes, "beast48");
    assert!(!down.online);
    assert!(down.last_seen.is_none() && down.report.is_none());
    assert!(down.error.as_ref().expect("reason").contains("127.0.0.1:9"));
}

#[test]
fn a_node_that_stops_answering_keeps_its_last_data_and_last_seen() {
    let dir = tmp("offline");
    let broken = Arc::new(AtomicBool::new(false));
    let config = hub(
        &dir,
        vec![node("max", &node_manager("max", None, broken.clone()))],
    );
    let (fleet, _) = open("large12", &config);
    let mut written = Written::new();
    poll_once(&config, &fleet, &mut written);
    let before = fleet.view("t").nodes[0].clone();
    assert!(before.online);

    broken.store(true, Ordering::SeqCst);
    poll_once(&config, &fleet, &mut written);
    let after = fleet.view("t").nodes[0].clone();
    assert!(!after.online);
    assert!(after.error.as_ref().expect("reason").contains("HTTP 500"));
    assert_eq!(
        after.last_seen, before.last_seen,
        "last_seen is the last success"
    );
    assert_eq!(after.report, before.report, "data is kept");

    broken.store(false, Ordering::SeqCst);
    poll_once(&config, &fleet, &mut written);
    let back = fleet.view("t").nodes[0].clone();
    assert!(back.online && back.error.is_none());
}

#[test]
fn each_node_is_sent_its_own_token() {
    let dir = tmp("token");
    std::fs::write(dir.join("good.token"), format!("{TOKEN}\n")).expect("token file");
    std::fs::write(dir.join("bad.token"), "wrong-token\n").expect("token file");
    let up = Arc::new(AtomicBool::new(false));
    let url = node_manager("max", Some(TOKEN), up);
    let with = |file: Option<&str>| HubNode {
        name: file.unwrap_or("none").replace('.', "-"),
        url: url.clone(),
        token_file: file.map(|f| dir.join(f)),
        ca_file: None,
    };
    let nodes = vec![
        with(Some("good.token")),
        with(Some("bad.token")),
        with(None),
        with(Some("missing.token")),
    ];
    let config = hub(&dir, nodes);
    let (fleet, _) = open("large12", &config);
    poll_once(&config, &fleet, &mut Written::new());
    let view = fleet.view("t");
    assert!(find(&view.nodes, "good-token").online);
    for (name, reason) in [
        ("bad-token", "HTTP 401: wrong bearer token"),
        ("none", "HTTP 401"),
        ("missing-token", "cannot read token file"),
    ] {
        let node = find(&view.nodes, name);
        assert!(!node.online, "{name}");
        assert!(
            node.error.as_ref().expect("reason").contains(reason),
            "{name}: {:?}",
            node.error
        );
    }
}

#[test]
fn a_restarted_hub_shows_powered_down_nodes_from_its_cache() {
    let dir = tmp("restart");
    let up = Arc::new(AtomicBool::new(false));
    let live = hub(&dir, vec![node("max", &node_manager("max", None, up))]);
    let (fleet, _) = open("large12", &live);
    poll_once(&live, &fleet, &mut Written::new());
    let seen = fleet.view("t").nodes[0].last_seen.clone().expect("seen");

    // Restart: max is now powered down, and a node was added.
    let later = hub(
        &dir,
        vec![
            node("max", "http://127.0.0.1:9"),
            node("super", "http://127.0.0.1:9"),
        ],
    );
    let (fleet, problems) = open("large12", &later);
    assert!(problems.is_empty(), "{problems:?}");
    let max = fleet.view("t").nodes[0].clone();
    assert!(!max.online, "nothing is online before the first pull");
    assert_eq!(max.last_seen.as_deref(), Some(seen.as_str()));
    assert_eq!(max.url, "http://127.0.0.1:9", "the configured URL wins");
    assert_eq!(
        max.report.as_ref().expect("cached report").placements.len(),
        1
    );

    poll_once(&later, &fleet, &mut Written::new());
    let view = fleet.view("t");
    assert!(!find(&view.nodes, "max").online);
    assert!(
        find(&view.nodes, "max").report.is_some(),
        "cached data survives a failed pull"
    );
    assert!(find(&view.nodes, "super").report.is_none());

    // A node dropped from the configuration is dropped from the view.
    let (fleet, _) = open(
        "large12",
        &hub(&dir, vec![node("super", "http://127.0.0.1:9")]),
    );
    assert_eq!(fleet.view("t").nodes.len(), 1);
}

#[test]
fn cache_writes_are_rate_limited() {
    let dir = tmp("ratelimit");
    let up = Arc::new(AtomicBool::new(false));
    let mut config = hub(&dir, vec![node("max", &node_manager("max", None, up))]);
    let (fleet, _) = open("large12", &config);
    let mut written = Written::new();
    let file = config.cache_dir.join("max.toml");

    poll_once(&config, &fleet, &mut written);
    let first = std::fs::read_to_string(&file).expect("cache written on first success");
    std::fs::write(&file, "marker").expect("marker");
    poll_once(&config, &fleet, &mut written);
    assert_eq!(
        std::fs::read_to_string(&file).expect("reads"),
        "marker",
        "not rewritten yet"
    );

    config.cache_write_secs = 0;
    poll_once(&config, &fleet, &mut written);
    let again = std::fs::read_to_string(&file).expect("reads");
    assert_ne!(again, "marker", "rewritten once the interval has passed");
    assert_eq!(again.lines().count(), first.lines().count());
    assert!(
        !config.cache_dir.join("max.tmp").exists(),
        "temp file renamed away"
    );
}

#[test]
fn bad_cache_files_are_skipped_and_named() {
    let dir = tmp("badcache");
    std::fs::write(dir.join("max.toml"), "name = 3").expect("written");
    std::fs::write(dir.join("notes.txt"), "ignored").expect("written");
    let (views, problems) = load_all(&dir);
    assert!(views.is_empty());
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("max.toml"));
    assert_eq!(load_all(&dir.join("missing")), (vec![], vec![]));
}

#[test]
fn node_names_cannot_escape_the_cache_directory() {
    let dir = tmp("names");
    assert_eq!(
        file_for(&dir, "large12").expect("plain"),
        dir.join("large12.toml")
    );
    for name in ["", "../etc", "a/b", ".hidden", "max toml", "x\\y"] {
        assert!(file_for(&dir, name).is_err(), "{name:?}");
    }
    let view = NodeView {
        name: "../escape".to_string(),
        url: String::new(),
        online: false,
        last_seen: None,
        error: None,
        report: None,
        facts: None,
        sessions: None,
        status: None,
    };
    assert!(save(&dir, &view).is_err());
}

#[test]
fn sessions_come_with_the_pull_and_an_older_node_just_has_none() {
    let dir = tmp("sessions");
    let nodes = vec![
        node(
            "max",
            &node_manager("max", None, Arc::new(AtomicBool::new(false))),
        ),
        node(
            "old",
            &node_manager("old", None, Arc::new(AtomicBool::new(false))),
        ),
    ];
    let config = hub(&dir, nodes);
    let (fleet, _) = open("large12", &config);
    poll_once(&config, &fleet, &mut Written::new());
    let view = fleet.view("now");
    let max = find(&view.nodes, "max");
    let agent = max.sessions.as_ref().expect("sessions").sessions[0]
        .agent
        .clone()
        .expect("agent");
    assert_eq!(
        (agent.cli.as_deref(), agent.model.as_deref(), agent.declared),
        (Some("claude"), Some("fable-5"), true)
    );
    // A node manager without /v1/sessions is still online.
    let old = find(&view.nodes, "old");
    assert!(old.online && old.sessions.is_none() && old.report.is_some());
}

#[test]
fn fleet_status_counts_what_is_current_and_judges_reachability() {
    use catalog_types::Level;
    use hub_store::status::fleet_status;
    let dir = tmp("status");
    let broken = Arc::new(AtomicBool::new(false));
    let off = Arc::new(AtomicBool::new(false));
    let nodes = vec![
        node("large12", &node_manager("large12", None, off.clone())),
        node("max", &node_manager("max", None, broken.clone())),
        node("old", &node_manager("old", None, off)),
        node("beast48", "http://127.0.0.1:9"),
    ];
    let config = hub(&dir, nodes);
    let (fleet, _) = open("large12", &config);
    poll_once(&config, &fleet, &mut Written::new());
    let rules = node_status::rules::load(None).expect("defaults");
    let seen = fleet.view("x").nodes[1]
        .last_seen
        .clone()
        .expect("large12 answered");
    let status = fleet_status(&fleet.view(&seen), &rules, &seen, None);
    // max is red by its own indicator; beast48 was never seen
    // (yellow); large12 is all green; old serves no status, so
    // only its being online counts.
    let order: Vec<_> = status
        .nodes
        .iter()
        .map(|n| (n.name.as_str(), n.worst))
        .collect();
    assert_eq!(
        order,
        [
            ("max", Level::Red),
            ("beast48", Level::Yellow),
            ("large12", Level::Green),
            ("old", Level::Green)
        ]
    );
    assert_eq!(
        (status.red, status.yellow, status.green, status.gray),
        (1, 1, 4, 0)
    );
    let never = &status.nodes[1].reach;
    assert_eq!(never.text, "offline, not seen by this hub yet");
    assert!(
        never
            .advice
            .as_deref()
            .is_some_and(|a| a.contains("fleetctl serve"))
    );
    assert!(status.nodes[3].status.is_none());

    // max stops answering: its last indicators stay for showing
    // but are no longer counted; its level is how long it is gone.
    broken.store(true, Ordering::SeqCst);
    poll_once(&config, &fleet, &mut Written::new());
    let at = |minutes: i64| {
        let seen = chrono::DateTime::parse_from_rfc3339(&seen).expect("stamp");
        (seen + chrono::Duration::minutes(minutes)).to_rfc3339()
    };
    let level_after = |minutes: i64, rules: &node_status::Rules| {
        let now = at(minutes);
        let status = fleet_status(&fleet.view(&now), rules, &now, None);
        let max = status
            .nodes
            .iter()
            .find(|n| n.name == "max")
            .expect("max")
            .clone();
        (
            max.worst,
            max.reach.text.clone(),
            status.red,
            max.status.is_some(),
        )
    };
    assert_eq!(
        level_after(5, &rules),
        (
            Level::Yellow,
            "offline, last seen 5 minutes ago".to_string(),
            0,
            true
        )
    );
    assert_eq!(
        level_after(3 * 60, &rules).1,
        "offline, last seen 3 hours ago"
    );
    let (worst, text, red, _) = level_after(3 * 24 * 60, &rules);
    assert_eq!(
        (worst, text.as_str(), red),
        (Level::Red, "offline, last seen 3 days ago", 1)
    );
    // A laptop named as expected to be away is gray, not red.
    let mut lenient = rules.clone();
    lenient.own = node_status::rules::parse("[reachability]\nexpected_offline = [\"max\"]\n", "t")
        .expect("parses");
    let (worst, text, red, _) = level_after(3 * 24 * 60, &lenient);
    assert_eq!((worst, red), (Level::Gray, 0));
    assert!(
        text.starts_with("offline, as expected for this node; last seen 3 days ago"),
        "{text}"
    );
}

#[test]
fn a_hub_records_history_where_its_configuration_says() {
    let dir = tmp("history-file");
    let file = dir.join("elsewhere").join("history.sqlite3");
    let config = HubSection {
        history_file: Some(file.clone()),
        ..hub(&dir, vec![])
    };
    let (fleet, problems) = open("max", &config);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(fleet.history().is_some());
    assert!(file.exists());
    let (_, _) = open("max", &hub(&dir, vec![]));
    assert!(
        dir.join("history.sqlite3").exists(),
        "default: beside the cache"
    );
}
