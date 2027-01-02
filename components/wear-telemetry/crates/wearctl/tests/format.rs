//! Wear-status bullet formatting against the committed smart-probe
//! fixtures: the exact line shapes of docs/wear-status.md.

use std::path::PathBuf;

use smart_probe::{DriveReport, normalize};
use wear_store::config::{DeviceConfig, DeviceKind};
use wearctl::format::{bullet, entry};

fn report(fixture: &str, path: &str, kind: DeviceKind) -> DriveReport {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../smart-probe/fixtures")
        .join(fixture);
    let raw = std::fs::read_to_string(file).expect("fixture readable");
    let root: serde_json::Value = serde_json::from_str(&raw).expect("fixture JSON");
    let device = DeviceConfig {
        path: path.to_owned(),
        kind: Some(kind),
        extra_args: Vec::new(),
        manufactured: None,
    };
    normalize(&root, &device)
}

#[test]
fn apple_nvme_bullet() {
    let r = report("apple-nvme.json", "/dev/disk0", DeviceKind::Nvme);
    assert_eq!(
        bullet(&r),
        "- /dev/disk0 (APPLE SSD AP1024R, SN 0ba01883a1a88233): wear 12%, \
         spare 100%, 142.5 TB written, media errors 0, 32 C"
    );
}

#[test]
fn small_tb_values_keep_two_decimals() {
    let r = report("nvme.json", "/dev/nvme0n1", DeviceKind::Nvme);
    assert_eq!(
        bullet(&r),
        "- /dev/nvme0n1 (NX-2TB 2280, SN 0025553000012): wear 0%, \
         spare 100%, 0.42 TB written, media errors 0, 32 C"
    );
}

#[test]
fn ata_bullet_marks_missing_error_log_unknown() {
    let r = report("usb-bridge.json", "/dev/sda", DeviceKind::Ata);
    assert_eq!(
        bullet(&r),
        "- /dev/sda (ORICO, SN YS2024079572911337HP): health passed, \
         reallocated 0, pending 0, uncorrectable 0, log errors unknown, 33 C"
    );
}

#[test]
fn empty_report_is_all_unknown_not_zero() {
    let root =
        serde_json::json!({"device": {"type": "nvme"}, "nvme_smart_health_information_log": {}});
    let device = DeviceConfig {
        path: "/dev/x".to_owned(),
        kind: None,
        extra_args: Vec::new(),
        manufactured: None,
    };
    assert_eq!(
        bullet(&normalize(&root, &device)),
        "- /dev/x (unknown, SN unknown): wear unknown, spare unknown, \
         unknown TB written, media errors unknown, unknown C"
    );
}

#[test]
fn untracked_drive_type_says_so() {
    let root = serde_json::json!({"device": {"type": "scsi"}, "model_name": "ST4000NM0063"});
    let device = DeviceConfig {
        path: "/dev/sdc".to_owned(),
        kind: None,
        extra_args: Vec::new(),
        manufactured: None,
    };
    assert_eq!(
        bullet(&normalize(&root, &device)),
        "- /dev/sdc (ST4000NM0063, SN unknown): drive type not tracked yet \
         (SAS: docs/issues.md ISSUE-3)"
    );
}

#[test]
fn entry_has_heading_blank_line_and_bullets() {
    let text = entry(
        "2026-12-20T16:22:34-08:00",
        &["- a".to_owned(), "- b".to_owned()],
    );
    assert_eq!(text, "## 2026-12-20T16:22:34-08:00\n\n- a\n- b\n");
}
