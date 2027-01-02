//! `fleetctl tls` through the built binary: a CA, a node
//! certificate signed by it, and no overwriting.

use std::path::PathBuf;
use std::process::{Command, Output};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fleetctl-tls-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn fleetctl(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fleetctl"))
        .args(args)
        .output()
        .expect("fleetctl runs")
}

#[test]
fn creates_a_ca_then_a_node_certificate_and_never_overwrites() {
    let dir = scratch("issue");
    let ca = dir.join("ca");
    let (ca_dir, out) = (ca.to_string_lossy(), dir.to_string_lossy());

    let made = fleetctl(&["tls", "ca", "--out", &ca_dir]);
    assert_eq!(made.status.code(), Some(0), "{made:?}");
    assert!(ca.join("fleet-ca.crt").is_file() && ca.join("fleet-ca.key").is_file());
    assert!(String::from_utf8_lossy(&made.stdout).contains("ca_file"));

    let cert = [
        "tls",
        "cert",
        "--ca",
        &ca_dir,
        "--name",
        "max",
        "--host",
        "max.local",
        "--host",
        "192.168.1.9",
        "--out",
        &out,
    ];
    let signed = fleetctl(&cert);
    assert_eq!(signed.status.code(), Some(0), "{signed:?}");
    let pem = std::fs::read_to_string(dir.join("max.crt")).expect("certificate");
    assert!(pem.starts_with("-----BEGIN CERTIFICATE-----"));
    assert!(
        std::fs::read_to_string(dir.join("max.key"))
            .expect("key")
            .contains("PRIVATE KEY")
    );

    for again in [&["tls", "ca", "--out", &ca_dir][..], &cert[..]] {
        let refused = fleetctl(again);
        assert_eq!(refused.status.code(), Some(2), "{again:?}");
        assert!(String::from_utf8_lossy(&refused.stderr).contains("already exists"));
    }
    let no_ca = fleetctl(&[
        "tls", "cert", "--ca", &out, "--name", "super", "--out", &out,
    ]);
    assert_eq!(no_ca.status.code(), Some(2));
    assert!(!dir.join("super.key").exists());
}
