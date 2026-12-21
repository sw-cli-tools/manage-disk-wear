//! End-to-end capture with a stub smartctl that replays fixtures:
//! exit 4 with JSON is captured, an open failure is a reported
//! skip, and a bad config is a typed error. No hardware.

use std::path::{Path, PathBuf};

use wearctl::capture::render;

/// A unique scratch directory per test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wearctl-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// A stub smartctl: replays the Apple fixture with exit 4 for
/// /dev/disk0 and fails to open anything else (exit 2).
fn stub(dir: &Path) -> PathBuf {
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../smart-probe/fixtures/apple-nvme.json");
    let script = dir.join("smartctl");
    let body = format!(
        "#!/bin/sh\nif [ \"$3\" = /dev/disk0 ]; then cat '{}'; exit 4; fi\nexit 2\n",
        fixture.display()
    );
    std::fs::write(&script, body).expect("stub written");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    script
}

fn config(dir: &Path, devices: &str) -> PathBuf {
    let path = dir.join("fleet.toml");
    let body = format!("[host]\nname = \"max\"\nrole = \"mac\"\n{devices}");
    std::fs::write(&path, body).expect("config written");
    path
}

#[test]
fn exit_4_drive_is_captured() {
    let dir = scratch("exit4");
    let cfg = config(
        &dir,
        "[[devices]]\npath = \"/dev/disk0\"\nkind = \"nvme\"\n",
    );
    let out = render(&cfg, &stub(&dir), "2026-12-20T16:22:34-08:00").expect("config loads");
    assert_eq!(
        out.entry,
        "## 2026-12-20T16:22:34-08:00\n\n- /dev/disk0 (APPLE SSD AP1024R, SN \
         0ba01883a1a88233): wear 12%, spare 100%, 142.5 TB written, media errors 0, 32 C\n"
    );
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unopenable_drive_is_a_skip_not_a_failure() {
    let dir = scratch("skip");
    let cfg = config(
        &dir,
        "[[devices]]\npath = \"/dev/disk0\"\n\n[[devices]]\npath = \"/dev/disk9\"\n",
    );
    let out = render(&cfg, &stub(&dir), "2026-12-20T16:22:34-08:00").expect("config loads");
    assert_eq!(out.entry.lines().filter(|l| l.starts_with("- ")).count(), 1);
    assert_eq!(out.skipped.len(), 1);
    assert!(out.skipped[0].contains("/dev/disk9"), "{:?}", out.skipped);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_config_is_a_typed_error() {
    let dir = scratch("nocfg");
    let err = render(&dir.join("absent.toml"), &stub(&dir), "t").expect_err("no config");
    assert!(err.to_string().contains("absent.toml"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}
