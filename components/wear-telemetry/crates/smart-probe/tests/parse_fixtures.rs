//! Parser tests against the committed fixtures: one test per
//! drive shape, asserting the normalized fields exactly.

use std::path::PathBuf;

use smart_probe::report::DriveKind;
use smart_probe::{DriveReport, normalize};
use wear_store::config::{DeviceConfig, DeviceKind};

/// This crate's fixtures directory.
fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

/// Load and parse one fixture for a device with the given kind.
fn parse(name: &str, kind: Option<DeviceKind>) -> DriveReport {
    let raw = std::fs::read_to_string(fixtures().join(name)).expect("fixture readable");
    let root: serde_json::Value = serde_json::from_str(&raw).expect("fixture is valid JSON");
    let device = DeviceConfig {
        path: "/dev/test".to_owned(),
        kind,
        extra_args: Vec::new(),
        manufactured: None,
    };
    normalize(&root, &device)
}

#[test]
fn nvme_fixture() {
    let report = parse("nvme.json", Some(DeviceKind::Nvme));
    assert_eq!(report.kind, DriveKind::Nvme);
    assert_eq!(report.model.as_deref(), Some("NX-2TB 2280"));
    assert_eq!(report.serial.as_deref(), Some("0025553000012"));
    assert_eq!(report.temperature_c, Some(32.0));
    let wear = report.nvme.expect("nvme wear parsed");
    assert_eq!(wear.percentage_used, Some(0.0));
    assert_eq!(wear.available_spare_pct, Some(100.0));
    assert_eq!(wear.available_spare_threshold_pct, Some(1.0));
    assert_eq!(wear.media_errors, Some(0));
    // 826239 data units x 512,000 bytes (NVMe unit: 1000 x 512
    // bytes) = 0.423034368 TB (live capture).
    let tb = wear.data_units_written_tb.expect("TB computed");
    assert!((tb - 0.423_034_368).abs() < 1e-9, "TB was {tb}");
    assert!(report.unsupported.is_empty(), "{:?}", report.unsupported);
    assert!(report.ata.is_none());
}

#[test]
fn sata_ssd_fixture() {
    let report = parse("sata-ssd.json", Some(DeviceKind::Ata));
    assert_eq!(report.kind, DriveKind::Ata);
    assert_eq!(report.model.as_deref(), Some("CT1000BX500SSD1"));
    assert_eq!(report.serial.as_deref(), Some("2432E8BE0D9B"));
    assert_eq!(report.temperature_c, Some(29.0));
    let wear = report.ata.expect("ata wear parsed");
    assert_eq!(wear.health.as_deref(), Some("passed"));
    assert_eq!(wear.reallocated_sectors, Some(0));
    assert_eq!(wear.pending_sectors, Some(0));
    assert_eq!(wear.uncorrectable_sectors, Some(0));
    // Live direct-ATA capture (beast48): this Crucial drive
    // exposes no ata_smart_error_log in its JSON, so the field
    // stays None, never zero.
    assert_eq!(wear.error_log_count, None);
    assert!(report.unsupported.is_empty(), "{:?}", report.unsupported);
    assert!(report.nvme.is_none());
}

#[test]
fn spinning_hd_fixture() {
    let report = parse("spinning-hd.json", Some(DeviceKind::Ata));
    assert_eq!(report.kind, DriveKind::Ata);
    assert_eq!(report.model.as_deref(), Some("HGST HUH721010ALE604"));
    assert_eq!(report.serial.as_deref(), Some("2YG7XAWD"));
    let wear = report.ata.expect("ata wear parsed");
    assert_eq!(wear.health.as_deref(), Some("passed"));
    assert_eq!(wear.reallocated_sectors, Some(0));
    assert_eq!(wear.pending_sectors, Some(0));
    assert_eq!(wear.uncorrectable_sectors, Some(0));
    // This drive exposes no ata_smart_error_log in its JSON: the
    // field stays None, never zero.
    assert_eq!(wear.error_log_count, None);
    assert_eq!(report.temperature_c, Some(32.0));
    assert!(report.unsupported.is_empty(), "{:?}", report.unsupported);
}

#[test]
fn usb_bridge_fixture() {
    // Device type "sat" (a USB SAT bridge) is ATA.
    let report = parse("usb-bridge.json", None);
    assert_eq!(report.kind, DriveKind::Ata);
    assert_eq!(report.model.as_deref(), Some("ORICO"));
    assert_eq!(report.serial.as_deref(), Some("YS2024079572911337HP"));
    let wear = report.ata.expect("ata wear parsed through the bridge");
    assert_eq!(wear.reallocated_sectors, Some(0));
    assert_eq!(wear.pending_sectors, Some(0));
    assert_eq!(wear.uncorrectable_sectors, Some(0));
    assert_eq!(wear.error_log_count, None);
    assert_eq!(report.temperature_c, Some(33.0));
    assert!(report.unsupported.is_empty(), "{:?}", report.unsupported);
}

#[test]
fn missing_fields_are_named_not_guessed() {
    // A drive whose health log lacks several tracked fields: the
    // report names each gap instead of inventing a value.
    let root: serde_json::Value = serde_json::from_str(
        r#"{
        "device": {"name": "/dev/nvme9", "type": "nvme", "protocol": "NVMe"},
        "model_name": "Sparse NVMe",
        "nvme_smart_health_information_log": {
            "percentage_used": 11,
            "temperature": 40
        },
        "temperature": {"current": 40}
    }"#,
    )
    .expect("inline json");
    let device = DeviceConfig {
        path: "/dev/nvme9".to_owned(),
        kind: Some(DeviceKind::Nvme),
        extra_args: Vec::new(),
        manufactured: None,
    };
    let report = normalize(&root, &device);
    let wear = report.nvme.expect("wear object exists");
    assert_eq!(wear.percentage_used, Some(11.0));
    assert_eq!(wear.available_spare_pct, None);
    assert_eq!(wear.data_units_written_tb, None);
    for name in [
        "nvme.available_spare",
        "nvme.available_spare_threshold",
        "nvme.media_errors",
        "nvme.data_units_written",
    ] {
        assert!(
            report.unsupported.iter().any(|u| u == name),
            "unsupported should name {name}: {:?}",
            report.unsupported
        );
    }
    assert_eq!(report.serial, None);
}

#[test]
fn apple_nvme_fixture() {
    // Internal Apple SSD on macOS (max, smartctl 7.5, disk0).
    // smartctl exits 4 for it (Error Information Log refused) but
    // the health log is complete.
    let report = parse("apple-nvme.json", Some(DeviceKind::Nvme));
    assert_eq!(report.kind, DriveKind::Nvme);
    assert_eq!(report.model.as_deref(), Some("APPLE SSD AP1024R"));
    assert_eq!(report.serial.as_deref(), Some("0ba01883a1a88233"));
    assert_eq!(report.temperature_c, Some(32.0));
    let wear = report.nvme.expect("nvme wear parsed");
    assert_eq!(wear.percentage_used, Some(12.0));
    assert_eq!(wear.available_spare_pct, Some(100.0));
    assert_eq!(wear.available_spare_threshold_pct, Some(99.0));
    assert_eq!(wear.media_errors, Some(0));
    // 278302746 units x 512,000 bytes; smartctl prints "[142 TB]".
    let tb = wear.data_units_written_tb.expect("TB computed");
    assert!((tb - 142.491_005_952).abs() < 1e-6, "TB was {tb}");
    assert!(report.unsupported.is_empty(), "{:?}", report.unsupported);
}

#[test]
fn media_rotation_and_power_on_hours_come_from_the_answer() {
    use smart_probe::Media;
    let seen = |name: &str, kind| {
        let r = parse(name, kind);
        (r.media, r.rotation_rpm, r.power_on_hours)
    };
    assert_eq!(seen("nvme.json", None), (Media::NvmeSsd, None, Some(5398)));
    assert_eq!(
        seen("apple-nvme.json", Some(DeviceKind::Nvme)).0,
        Media::NvmeSsd
    );
    assert_eq!(
        seen("sata-ssd.json", None),
        (Media::SataSsd, Some(0), Some(3220))
    );
    assert_eq!(
        seen("spinning-hd.json", None),
        (Media::HardDisk, Some(7200), Some(60243))
    );
    assert_eq!(
        seen("usb-bridge.json", None).0,
        Media::SataSsd,
        "a bridged drive is what it reports"
    );
    assert_eq!(Media::Unknown.name(), None);
}
