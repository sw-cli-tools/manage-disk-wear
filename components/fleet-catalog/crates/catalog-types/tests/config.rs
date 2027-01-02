//! Node configuration loading: the committed example parses,
//! defaults apply, and bad input is a typed error.

use std::path::PathBuf;

use catalog_types::config::{ConfigError, load};

fn tmp_file(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("catalog-types-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    let path = dir.join("node.toml");
    std::fs::write(&path, text).expect("fixture written");
    path
}

#[test]
fn committed_example_parses() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../config/node.toml");
    let config = load(&path).expect("example config loads");
    assert_eq!(config.node.name, "example-arch-node");
    assert_eq!(config.node.role.as_deref(), Some("arch"));
    let wear = config.wear.expect("wear section");
    assert_eq!(wear.snapshots, PathBuf::from("snapshots"));
    assert_eq!(config.serve.bind, "127.0.0.1:7600");
    assert_eq!(config.serve.refresh_secs, 300);
    assert_eq!(config.scan.roots, [PathBuf::from("/home/example/github")]);
    assert!(!config.hub.enabled && config.hub.nodes.is_empty());
    assert_eq!(
        config.terminal,
        catalog_types::config::TerminalSection::default()
    );
    assert!(!config.terminal.enabled, "terminals are off unless enabled");
    assert_eq!(config.scan.max_depth, 6);
    assert_eq!(config.scan.skip, ["target", "node_modules"]);
}

#[test]
fn defaults_apply_when_omitted() {
    let path = tmp_file("defaults", "[node]\nname = \"n\"\n[scan]\nroots = []\n");
    let config = load(&path).expect("loads");
    assert_eq!(config.scan.max_depth, 6);
    assert_eq!(config.scan.skip, ["target", "node_modules"]);
    assert!(config.node.role.is_none() && config.wear.is_none());
    assert_eq!(config.serve.bind, "127.0.0.1:7600");
    assert_eq!(config.serve.refresh_secs, 300);
    assert!(config.serve.token_file.is_none());
    assert_eq!(
        config.clean.audit_log,
        PathBuf::from("state/clean-audit.toml")
    );
}

#[test]
fn missing_file_is_a_read_error() {
    let err = load(&PathBuf::from("/nonexistent/node.toml")).expect_err("must fail");
    assert!(matches!(err, ConfigError::Read { .. }), "{err}");
}

#[test]
fn bad_toml_is_a_parse_error() {
    let path = tmp_file("bad", "[node]\nname = 3\n");
    let err = load(&path).expect_err("must fail");
    assert!(matches!(err, ConfigError::Parse { .. }), "{err}");
    assert!(err.to_string().contains("node.toml"), "{err}");
}

#[test]
fn hub_section_lists_nodes() {
    let path = tmp_file(
        "hub",
        "[node]\nname = \"large12\"\n[scan]\nroots = []\n[hub]\nenabled = true\npoll_secs = 30\n\
         [[hub.nodes]]\nname = \"large12\"\nurl = \"http://127.0.0.1:7600\"\n\
         [[hub.nodes]]\nname = \"max\"\nurl = \"http://max:7600\"\ntoken_file = \"/etc/fleetctl/max.token\"\n",
    );
    let config = load(&path).expect("loads");
    assert!(!config.clean.remote, "deleting over HTTP is off by default");
    let hub = config.hub;
    assert!(hub.enabled);
    assert_eq!(hub.poll_secs, 30);
    assert_eq!(hub.cache_dir, PathBuf::from("state/hub"));
    let names: Vec<_> = hub.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["large12", "max"]);
    assert_eq!(
        hub.nodes[1].token_file,
        Some(PathBuf::from("/etc/fleetctl/max.token"))
    );
    assert_eq!(hub.nodes[0].token_file, None);
    assert_eq!(
        (hub.ca_file.clone(), hub.nodes[0].ca_file.clone()),
        (None, None)
    );
}

#[test]
fn the_hub_ca_applies_to_nodes_without_their_own() {
    let path = tmp_file(
        "hub-ca",
        "[node]\nname = \"large12\"\n[scan]\nroots = []\n\
         [serve]\ntls_cert = \"/etc/fleetctl/large12.crt\"\ntls_key = \"/etc/fleetctl/large12.key\"\n\
         [hub]\nca_file = \"/etc/fleetctl/fleet-ca.crt\"\n\
         [[hub.nodes]]\nname = \"large12\"\nurl = \"https://large12:7600\"\n\
         [[hub.nodes]]\nname = \"cloud1\"\nurl = \"https://cloud1.example\"\nca_file = \"/etc/fleetctl/other.crt\"\n",
    );
    let config = load(&path).expect("loads");
    assert_eq!(
        config.serve.tls_cert,
        Some(PathBuf::from("/etc/fleetctl/large12.crt"))
    );
    assert_eq!(
        config.serve.tls_key,
        Some(PathBuf::from("/etc/fleetctl/large12.key"))
    );
    let nodes = config.hub.trusted_nodes();
    assert_eq!(
        nodes[0].ca_file,
        Some(PathBuf::from("/etc/fleetctl/fleet-ca.crt"))
    );
    assert_eq!(
        nodes[1].ca_file,
        Some(PathBuf::from("/etc/fleetctl/other.crt"))
    );
    assert_eq!(
        config.hub.nodes[0].ca_file, None,
        "the configuration itself is unchanged"
    );
}

#[test]
fn remote_cleanup_is_opt_in() {
    let path = tmp_file(
        "clean-remote",
        "[node]\nname = \"beast48\"\n[scan]\nroots = []\n[clean]\nremote = true\n",
    );
    let clean = load(&path).expect("loads").clean;
    assert!(clean.remote);
    assert_eq!(clean.audit_log, PathBuf::from("state/clean-audit.toml"));
}

#[test]
fn a_tmux_socket_must_be_a_name_not_a_path() {
    let dir = std::env::temp_dir().join(format!("catalog-socket-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let path = dir.join("node.toml");
    let with = |socket: &str| {
        let text = format!(
            "[node]\nname = \"n\"\n[scan]\nroots = []\n[terminal]\ntmux_socket = \"{socket}\"\n"
        );
        std::fs::write(&path, text).expect("written");
        catalog_types::config::load(&path)
    };
    for bad in ["/tmp/fleet/tmux.sock", "dir/name", "", "two words"] {
        let err = with(bad).expect_err(bad).to_string();
        assert!(
            err.contains("[terminal] tmux_socket") && err.contains("not a path"),
            "{bad}: {err}"
        );
    }
    for good in ["fleet", "fleet-b_2.x"] {
        let config = with(good).expect(good);
        assert_eq!(config.terminal.tmux_socket.as_deref(), Some(good));
    }
    std::fs::remove_dir_all(&dir).ok();
}
