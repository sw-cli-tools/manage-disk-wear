//! `fleetctl update` without an `[update]` section refuses and says
//! what to add; no test here pulls or builds anything.

use std::process::Command;

#[test]
fn update_without_an_update_section_says_what_to_add() {
    let dir = std::env::temp_dir().join(format!("fleetctl-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let config = dir.join("node.toml");
    std::fs::write(&config, "[node]\nname = \"testnode\"\n[scan]\nroots = []\n").expect("config");
    let out = Command::new(env!("CARGO_BIN_EXE_fleetctl"))
        .args(["update", "--config", config.to_str().expect("utf-8")])
        .output()
        .expect("runs");
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("[update]"), "{said}");
}
