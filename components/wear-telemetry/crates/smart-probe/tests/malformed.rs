//! Hostile-input tests: truncated, type-swapped, and pathological
//! JSON must produce typed, empty reports -- never a panic.

use smart_probe::normalize;
use smart_probe::report::DriveKind;
use wear_store::config::{DeviceConfig, DeviceKind};

fn device(kind: Option<DeviceKind>) -> DeviceConfig {
    DeviceConfig {
        path: "/dev/test".to_owned(),
        kind,
        extra_args: Vec::new(),
        manufactured: None,
    }
}

#[test]
fn truncated_json_yields_empty_report() {
    // The nvme fixture cut off mid-object.
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/nvme.json"))
        .expect("fixture readable");
    let cut = &raw[..raw.len() / 2];
    // If the truncation still parses, normalization must be safe;
    // if it does not parse, serde_json's error is the caller's
    // typed value. Either way: no panic.
    if let Ok(root) = serde_json::from_str::<serde_json::Value>(cut) {
        let report = normalize(&root, &device(Some(DeviceKind::Nvme)));
        assert!(report.nvme.is_none() || !report.unsupported.is_empty());
    }
}

#[test]
fn wrong_types_everywhere_never_panics() {
    let root: serde_json::Value = serde_json::from_str(
        r#"{
        "device": {"name": 42, "type": [], "protocol": null},
        "model_name": 123,
        "serial_number": {"steal": "keys"},
        "temperature": {"current": "hot"},
        "smart_status": 5,
        "nvme_smart_health_information_log": [],
        "ata_smart_attributes": {"table": "nope"},
        "ata_smart_error_log": {"count": "many"}
    }"#,
    )
    .expect("inline json");
    let report = normalize(&root, &device(Some(DeviceKind::Ata)));
    assert_eq!(report.kind, DriveKind::Ata, "type array is not a kind");
    assert_eq!(report.model, None, "number is not a model");
    assert_eq!(report.serial, None);
    assert_eq!(report.temperature_c, None);
    assert!(report.nvme.is_none());
    assert!(report.ata.is_none());
}

#[test]
fn deep_nesting_is_typed_not_fatal() {
    // 1,000 nested arrays: serde_json has its own recursion limit
    // and returns an error; if it parses, normalization stays safe.
    let mut raw = "[".repeat(1_000);
    raw.push('1');
    raw.push_str(&"]".repeat(1_000));
    let root = serde_json::from_str::<serde_json::Value>(&raw).ok();
    if let Some(root) = root {
        let report = normalize(&root, &device(None));
        assert_eq!(report.kind, DriveKind::Unknown);
    }
}

#[test]
fn empty_object_is_all_none() {
    let root: serde_json::Value = serde_json::from_str("{}").expect("inline json");
    let report = normalize(&root, &device(None));
    assert_eq!(report.kind, DriveKind::Unknown);
    assert_eq!(report.model, None);
    assert!(report.nvme.is_none());
    assert!(report.ata.is_none());
    assert!(report.unsupported.is_empty());
}

#[test]
fn huge_and_negative_numbers_stay_typed() {
    let root: serde_json::Value = serde_json::from_str(
        r#"{
        "device": {"type": "nvme"},
        "nvme_smart_health_information_log": {
            "percentage_used": -1e9,
            "data_units_written": 18446744073709551615
        }
    }"#,
    )
    .expect("inline json");
    let report = normalize(&root, &device(Some(DeviceKind::Nvme)));
    let wear = report.nvme.expect("wear object exists");
    assert_eq!(wear.percentage_used, Some(-1e9), "kept as-is, not clamped");
    assert_eq!(
        wear.data_units_written_tb,
        Some(u64::MAX as f64 * 512_000.0 / 1e12),
        "u64 ceiling converts"
    );
}

#[test]
fn null_everything_is_none() {
    let root: serde_json::Value = serde_json::from_str(
        r#"{
        "device": {"type": "ata"},
        "model_name": null,
        "serial_number": null,
        "temperature": {"current": null},
        "smart_status": {"passed": null},
        "ata_smart_attributes": {"table": null},
        "ata_smart_error_log": {"count": null}
    }"#,
    )
    .expect("inline json");
    let report = normalize(&root, &device(Some(DeviceKind::Ata)));
    assert_eq!(report.model, None);
    assert_eq!(report.temperature_c, None);
    assert!(report.ata.is_none());
    assert!(
        report
            .unsupported
            .iter()
            .any(|u| u == "ata.attributes_table"),
        "missing table is named: {:?}",
        report.unsupported
    );
}
