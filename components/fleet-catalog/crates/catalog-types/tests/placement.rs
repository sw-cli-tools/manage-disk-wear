//! Placement serialization: TOML round trip, and unknown fields
//! are left out instead of written as placeholders.

use std::path::PathBuf;

use catalog_types::{BuildDir, GitState, Placement, Usage};

fn sample() -> Placement {
    Placement {
        project: "github.com/o/r".to_string(),
        node: "large12".to_string(),
        path: PathBuf::from("/home/me/github/r"),
        git: Some(GitState {
            remote: Some("git@github.com:o/r.git".to_string()),
            branch: Some("main".to_string()),
            dirty: true,
            ahead: Some(2),
            behind: None,
            last_commit: None,
        }),
        usage: Some(Usage {
            total_bytes: 30,
            source_bytes: 5,
            git_bytes: 5,
            build_bytes: 20,
        }),
        build_dirs: vec![BuildDir {
            path: PathBuf::from("target/debug"),
            kind: "cargo-profile".to_string(),
            profile: "debug".to_string(),
            triple: None,
            bytes: 20,
            built_at: None,
        }],
        saga: None,
        errors: vec![],
        measuring: false,
    }
}

#[test]
fn toml_round_trip() {
    let text = toml::to_string_pretty(&sample()).expect("serializes");
    let back: Placement = toml::from_str(&text).expect("parses");
    assert_eq!(back, sample());
}

#[test]
fn unknown_values_are_omitted() {
    let text = toml::to_string_pretty(&sample()).expect("serializes");
    for absent in [
        "behind",
        "last_commit",
        "saga",
        "errors",
        "triple",
        "measuring",
    ] {
        assert!(!text.contains(absent), "{absent} in:\n{text}");
    }
}

/// A row whose sizes are still being measured says so, and old
/// rows without the field read as measured.
#[test]
fn measuring_is_written_only_when_true() {
    let mut row = sample();
    row.measuring = true;
    let text = toml::to_string_pretty(&row).expect("serializes");
    assert!(text.contains("measuring = true"), "{text}");
    let back: Placement = toml::from_str(&text).expect("parses");
    assert!(back.measuring);
}
