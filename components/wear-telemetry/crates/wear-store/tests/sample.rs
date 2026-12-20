//! Sample construction and TOML round-trip tests.

use wear_store::sample::Sample;
use wear_store::series::StoreError;

fn valid() -> Sample {
    Sample::new("2026-12-20T14:55:00-08:00", "large12", "/dev/sda")
        .expect("valid sample")
        .serial_with("YS2024079572911337HP")
}

#[test]
fn new_accepts_rfc3339() {
    let s = valid();
    assert_eq!(s.host, "large12");
    assert_eq!(s.device, "/dev/sda");
}

#[test]
fn new_rejects_non_rfc3339() {
    let err = Sample::new("Dec 20 2026 3pm", "large12", "/dev/sda").expect_err("bad timestamp");
    assert!(matches!(err, StoreError::BadTimestamp { .. }), "got {err}");
}

#[test]
fn key_uses_host_and_serial() {
    let s = valid().serial_with("0025553000012");
    assert_eq!(s.key(), "large12-0025553000012");
}

#[test]
fn key_falls_back_to_sanitized_device() {
    let s = Sample::new("2026-12-20T14:55:00-08:00", "large12", "/dev/sda").expect("valid");
    assert_eq!(s.key(), "large12-_dev_sda");
}

#[test]
fn toml_round_trip() {
    let s = valid().serial_with("SER").temperature_with(32.0);
    let text = toml::to_string_pretty(&s).expect("serializes");
    let back: Sample = toml::from_str(&text).expect("parses");
    assert_eq!(back, s);
}
