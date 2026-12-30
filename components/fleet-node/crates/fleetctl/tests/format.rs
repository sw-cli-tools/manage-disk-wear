//! Report renderings: the human table's shape, unknown values,
//! and TOML/JSON round trips of the same report.

use std::path::PathBuf;

use catalog_types::{GitState, NodeReport, Placement, SagaStatus, Usage};
use fleetctl::cli::Format;
use fleetctl::format::{human_bytes, render};
use fleetctl::projects::table;

fn placement(name: &str) -> Placement {
    Placement {
        project: format!("github.com/o/{name}"),
        node: "large12".to_string(),
        path: PathBuf::from(format!("/home/me/github/{name}")),
        git: Some(GitState {
            branch: Some("main".to_string()),
            dirty: true,
            ahead: Some(2),
            behind: Some(0),
            ..GitState::default()
        }),
        usage: Some(Usage {
            total_bytes: 3 * 1024 * 1024 * 1024,
            source_bytes: 1024,
            git_bytes: 0,
            build_bytes: 1536 * 1024 * 1024,
        }),
        build_dirs: vec![],
        saga: Some(SagaStatus {
            name: "linux-telemetry".to_string(),
            status: "active".to_string(),
            current_step: 9,
            step_slug: Some("fleet-wear-baseline".to_string()),
            step_status: Some("in-progress".to_string()),
        }),
        errors: vec![],
        measuring: false,
    }
}

fn report() -> NodeReport {
    let mut bare = placement("bare");
    bare.git = None;
    bare.usage = None;
    bare.saga = None;
    bare.errors = vec!["cannot run git".to_string()];
    NodeReport {
        node: "large12".to_string(),
        generated_at: None,
        problems: vec![],
        placements: vec![placement("full"), bare],
    }
}

#[test]
fn human_bytes_uses_binary_units() {
    assert_eq!(human_bytes(0), "0 B");
    assert_eq!(human_bytes(1023), "1023 B");
    assert_eq!(human_bytes(1024), "1.0 KiB");
    assert_eq!(human_bytes(1536 * 1024 * 1024), "1.5 GiB");
    assert_eq!(human_bytes(u64::MAX), "16777216.0 TiB");
}

#[test]
fn human_table_has_a_heading_and_one_line_per_placement() {
    let text = render(&report(), Format::Human, table);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert_eq!(
        lines[3],
        "2 checkouts (1 with uncommitted changes): 3.0 GiB on disk = 1.5 GiB build output + 0 B git + 1.0 KiB source"
    );
    assert!(lines[0].starts_with("PROJECT"), "{text}");
    for want in [
        "github.com/o/full",
        "/home/me/github/full",
        "main",
        "dirty +2 -0",
        "linux-telemetry 009-fleet-wear-baseline (in-progress)",
        "3.0 GiB",
        "1.5 GiB",
    ] {
        assert!(lines[1].contains(want), "{want} missing from: {}", lines[1]);
    }
    assert!(
        lines.iter().all(|l| !l.ends_with(' ')),
        "no trailing spaces"
    );
}

#[test]
fn unknown_values_say_unknown() {
    let text = render(&report(), Format::Human, table);
    let bare = text.lines().nth(2).expect("second placement");
    assert_eq!(bare.matches("unknown").count(), 4, "{bare}");
    assert!(bare.contains(" - "), "no saga prints a dash: {bare}");
}

#[test]
fn empty_report_is_the_heading_and_zero_totals() {
    let empty = NodeReport {
        node: "n".to_string(),
        generated_at: None,
        problems: vec![],
        placements: vec![],
    };
    let text = render(&empty, Format::Human, table);
    assert_eq!(text.lines().count(), 2);
    assert!(text.ends_with("0 checkouts (0 with uncommitted changes): 0 B on disk = 0 B build output + 0 B git + 0 B source\n"));
}

#[test]
fn toml_and_json_round_trip_the_report() {
    let toml_text = render(&report(), Format::Toml, table);
    let from_toml: NodeReport = toml::from_str(&toml_text).expect("TOML parses");
    assert_eq!(from_toml, report());
    let json_text = render(&report(), Format::Json, table);
    let from_json: NodeReport = serde_json::from_str(&json_text).expect("JSON parses");
    assert_eq!(from_json, report());
    assert!(toml_text.ends_with('\n') && json_text.ends_with('\n'));
}
