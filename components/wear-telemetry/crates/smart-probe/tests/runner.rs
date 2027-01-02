//! Runner tests: argument construction, nonzero exits that keep
//! their output, and missing binaries -- using stub programs, no
//! real smartctl and no hardware.

use std::path::PathBuf;

use smart_probe::{ProbeError, run, usable_output};
use wear_store::config::{DeviceConfig, DeviceKind};

fn device(path: &str, extra: &[&str]) -> DeviceConfig {
    DeviceConfig {
        path: path.to_owned(),
        kind: Some(DeviceKind::Ata),
        extra_args: extra.iter().map(|s| (*s).to_owned()).collect(),
        manufactured: None,
    }
}

fn temp_script(name: &str, body: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("smart-probe-{name}-{}.sh", std::process::id()));
    std::fs::write(&path, body).expect("script written");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("script made executable");
    path
}

#[test]
fn arguments_are_explicit_array_plus_extra_args() {
    // /bin/echo prints its argument list: the runner must have
    // passed exactly "-x -j DEVICE ..." with extra args last.
    let out = run(
        std::path::Path::new("/bin/echo"),
        &device("/dev/sda", &["-d", "sat"]),
    )
    .expect("echo succeeds");
    assert_eq!(out.trim(), "-x -j /dev/sda -d sat");
}

#[test]
fn nonzero_exit_keeps_the_json_it_printed() {
    // smartctl exits nonzero in cases that still print JSON; the
    // error value must carry it.
    let script = temp_script("nonzero", "#!/bin/sh\ncat /dev/null; echo '{}'; exit 4\n");
    let err = run(&script, &device("/dev/sda", &[])).expect_err("exit 4 is an error");
    match err {
        ProbeError::Failed {
            device,
            exit,
            stdout,
            ..
        } => {
            assert_eq!(device, "/dev/sda");
            assert_eq!(exit, 4);
            assert_eq!(stdout.trim(), "{}");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    std::fs::remove_file(&script).ok();
}

#[test]
fn missing_binary_is_a_spawn_error() {
    let err = run(
        std::path::Path::new("/nonexistent/smartctl"),
        &device("/dev/sda", &[]),
    )
    .expect_err("missing binary");
    assert!(matches!(err, ProbeError::Spawn { .. }), "got {err}");
}

fn failed(exit: i32, stdout: &str) -> ProbeError {
    ProbeError::Failed {
        device: "disk0".to_owned(),
        exit,
        stdout: stdout.to_owned(),
        stderr: String::new(),
    }
}

#[test]
fn exit_4_with_json_is_usable() {
    // macOS refuses the NVMe error log; SAS drives fail ATA-only
    // commands. Bit 2 alone still means complete JSON.
    let err = failed(4, "{\"device\": {}}\n");
    assert_eq!(usable_output(&err), Some("{\"device\": {}}\n"));
}

#[test]
fn health_bits_with_json_are_usable() {
    // Bits 3-7 report drive health; the data is what we want.
    assert!(usable_output(&failed(4 | 8 | 64, "{}")).is_some());
}

#[test]
fn parse_and_open_failures_are_not_usable() {
    // Bit 0: command line did not parse; bit 1: device open failed.
    assert_eq!(usable_output(&failed(1, "{}")), None);
    assert_eq!(usable_output(&failed(2, "{}")), None);
    assert_eq!(usable_output(&failed(2 | 4, "{}")), None);
}

#[test]
fn empty_output_and_signals_are_not_usable() {
    assert_eq!(usable_output(&failed(4, "  \n")), None);
    assert_eq!(usable_output(&failed(-1, "{}")), None);
    let spawn = run(
        std::path::Path::new("/nonexistent/smartctl"),
        &device("/dev/sda", &[]),
    )
    .expect_err("missing binary");
    assert_eq!(usable_output(&spawn), None);
}
