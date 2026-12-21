//! Loader tests against the committed example files at the
//! repository root, plus rejection cases written to unique temp
//! paths (tests run in parallel).

use std::path::PathBuf;

use wear_store::config::{ConfigError, DeviceKind, HostRole, load_fleet, load_thresholds};

/// Repository root: four levels up from this crate's manifest
/// (crates/wear-store -> crates -> wear-telemetry -> components -> root).
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("..")
}

#[test]
fn example_fleet_loads() {
    let fleet =
        load_fleet(&repo_root().join("config/fleet.toml")).expect("example fleet.toml loads");
    assert!(!fleet.host.name.is_empty());
    assert_eq!(fleet.host.role, HostRole::Arch);
    assert!(!fleet.devices.is_empty(), "example fleet lists devices");
    assert!(fleet.devices.iter().all(|device| !device.path.is_empty()));
}

#[test]
fn example_mac_fleet_loads() {
    let fleet = load_fleet(&repo_root().join("config/fleet-mac.toml"))
        .expect("example fleet-mac.toml loads");
    assert_eq!(fleet.host.role, HostRole::Mac);
    assert_eq!(fleet.devices.len(), 1, "internal SSD only");
    assert_eq!(fleet.devices[0].path, "/dev/disk0");
    assert_eq!(fleet.devices[0].kind, Some(DeviceKind::Nvme));
}

#[test]
fn example_thresholds_load() {
    let thresholds = load_thresholds(&repo_root().join("config/thresholds.toml"))
        .expect("example thresholds.toml loads");
    assert!(thresholds.wear.warn_pct <= thresholds.wear.urgent_pct);
    assert!(thresholds.wear.urgent_pct <= thresholds.wear.retire_pct);
    assert!(thresholds.prune.keep_last >= 2);
    assert!(thresholds.ramdisk.is_some(), "example caps the RAM disk");
}

#[test]
fn missing_file_is_io_error() {
    let err = load_fleet(&repo_root().join("config/does-not-exist.toml")).unwrap_err();
    assert!(matches!(err, ConfigError::Io { .. }));
}

#[test]
fn malformed_toml_is_parse_error() {
    let path = temp_file("malformed");
    std::fs::write(&path, "not [ valid toml").unwrap();
    let err = load_fleet(&path).unwrap_err();
    assert!(matches!(err, ConfigError::Parse { .. }));
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn out_of_order_thresholds_rejected() {
    let path = temp_file("out-of-order");
    std::fs::write(
        &path,
        "[wear]\nwarn_pct = 90.0\nurgent_pct = 20.0\nretire_pct = 100.0\n\n\
         [prune]\nkeep_last = 16\nmax_age_days = 365\n",
    )
    .unwrap();
    let err = load_thresholds(&path).unwrap_err();
    assert!(matches!(err, ConfigError::Invalid { .. }));
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn keep_last_below_two_rejected() {
    let path = temp_file("keep-last");
    std::fs::write(
        &path,
        "[wear]\nwarn_pct = 50.0\nurgent_pct = 80.0\nretire_pct = 100.0\n\n\
         [prune]\nkeep_last = 1\nmax_age_days = 365\n",
    )
    .unwrap();
    let err = load_thresholds(&path).unwrap_err();
    assert!(matches!(err, ConfigError::Invalid { .. }));
    std::fs::remove_file(&path).unwrap();
}

/// Unique temp path per test: test tag plus process id.
fn temp_file(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("wear-store-{tag}-{}.toml", std::process::id()))
}
