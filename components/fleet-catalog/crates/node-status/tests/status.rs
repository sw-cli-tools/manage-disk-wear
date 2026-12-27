//! Thresholds, levels, and the status of a node, from hand-built
//! facts.

use catalog_types::{
    DriveWear, FileSystem, HostFacts, Level, NodeFacts, NodeReport, Placement, Usage,
};
use node_status::judge::judge;
use node_status::report::{exit_code, status, table};
use node_status::rules::{Limits, Rules, RulesFile, load, parse};

const NOW: &str = "2026-12-27T12:00:00-08:00";
const GIB: u64 = 1024 * 1024 * 1024;

fn rules(own: &str) -> Rules {
    let mut rules = load(None).expect("defaults parse");
    rules.own = parse(own, "test").expect("parses");
    rules
}

fn fs(mount: &str, size_gib: u64, free_gib: u64) -> FileSystem {
    FileSystem {
        mount_point: mount.to_string(),
        device: "/dev/x".to_string(),
        fs_type: None,
        size_bytes: size_gib * GIB,
        used_bytes: (size_gib - free_gib) * GIB,
        free_bytes: free_gib * GIB,
    }
}

fn drive(wear: f64, rate: f64) -> DriveWear {
    DriveWear {
        device: "/dev/nvme0".to_string(),
        model: Some("NX-2TB".to_string()),
        serial: Some("NV1".to_string()),
        collected_at: "2026-12-27T08:00:00-08:00".to_string(),
        samples: 30,
        wear_pct: Some(wear),
        spare_pct: Some(100.0),
        spare_threshold_pct: Some(10.0),
        written_tb: Some(40.0),
        media_errors: Some(0),
        wear_pct_per_month: Some(rate),
        written_tb_per_month: Some(1.0),
        rate_days: Some(29.0),
        rate_basis: Some("writes".to_string()),
        ..DriveWear::default()
    }
}

fn facts(node: &str, drives: Vec<DriveWear>, filesystems: Vec<FileSystem>) -> NodeFacts {
    NodeFacts {
        node: node.to_string(),
        role: None,
        generated_at: None,
        problems: vec![],
        host: HostFacts::default(),
        filesystems,
        drives,
    }
}

fn level(status: &catalog_types::NodeStatus, id: &str, subject_part: &str) -> Level {
    let found = status
        .indicators
        .iter()
        .find(|i| i.id == id && i.subject.contains(subject_part));
    found
        .unwrap_or_else(|| panic!("no {id} for {subject_part} in {status:#?}"))
        .level
}

#[test]
fn a_value_on_a_limit_takes_the_worse_level_in_either_direction() {
    let up = Limits {
        yellow: 50.0,
        red: 80.0,
    };
    let levels: Vec<_> = [49.9, 50.0, 79.9, 80.0]
        .iter()
        .map(|v| judge(*v, up))
        .collect();
    assert_eq!(
        levels,
        [Level::Green, Level::Yellow, Level::Yellow, Level::Red]
    );
    let down = Limits {
        yellow: 36.0,
        red: 12.0,
    };
    let levels: Vec<_> = [36.1, 36.0, 12.1, 12.0, f64::INFINITY]
        .iter()
        .map(|v| judge(*v, down))
        .collect();
    assert_eq!(
        levels,
        [
            Level::Green,
            Level::Yellow,
            Level::Yellow,
            Level::Red,
            Level::Green
        ]
    );
    assert_eq!(
        judge(f64::NAN, up),
        Level::Gray,
        "not a number is not green"
    );
}

#[test]
fn the_defaults_are_the_documented_ones() {
    let rules = load(None).expect("defaults");
    let d = rules.drive("large12", None, "/dev/nvme0");
    assert_eq!((d.wear_used.yellow, d.wear_used.red), (50.0, 80.0));
    assert_eq!((d.wear_rate.yellow, d.wear_rate.red), (0.5, 1.5));
    assert_eq!((d.time_left.yellow, d.time_left.red), (36.0, 12.0));
    assert_eq!((d.snapshot_age.yellow, d.snapshot_age.red), (2.0, 7.0));
    let root = rules.space("large12", "/", true);
    assert_eq!(
        (root.pct.yellow, root.pct.red, root.gib.yellow, root.gib.red),
        (20.0, 10.0, 20.0, 10.0)
    );
    let other = rules.space("large12", "/data", false);
    assert_eq!(
        (other.pct.yellow, other.pct.red, other.gib.red),
        (15.0, 5.0, 5.0)
    );
}

#[test]
fn a_file_replaces_tables_and_overrides_narrow_to_node_drive_and_mount() {
    let rules = rules(
        r#"
        [wear_used]
        yellow = 40
        red = 70
        [space.other]
        red_pct = 3
        [[drive]]
        node = "max"
        wear_used = { yellow = 30, red = 60 }
        [[drive]]
        serial = "NV9"
        wear_rate = { yellow = 0.1, red = 0.2 }
        [[filesystem]]
        mount_point = "/boot"
        ignore = true
        [[filesystem]]
        node = "max"
        mount_point = "/Volumes/scratch"
        yellow_gib = 50
        "#,
    );
    assert_eq!(
        rules
            .drive("large12", Some("NV1"), "/dev/nvme0")
            .wear_used
            .red,
        70.0
    );
    let mac = rules.drive("max", Some("NV1"), "disk0");
    assert_eq!((mac.wear_used.yellow, mac.wear_used.red), (30.0, 60.0));
    assert_eq!(
        mac.wear_rate.red, 1.5,
        "what the override leaves out falls back"
    );
    assert_eq!(
        rules
            .drive("large12", Some("NV9"), "/dev/nvme1")
            .wear_rate
            .red,
        0.2
    );
    let other = rules.space("large12", "/data", false);
    assert_eq!((other.pct.red, other.pct.yellow), (3.0, 15.0));
    assert!(rules.space("large12", "/boot", false).ignore);
    assert_eq!(
        rules.space("max", "/Volumes/scratch", false).gib.yellow,
        50.0
    );
    assert_eq!(
        rules.space("large12", "/Volumes/scratch", false).gib.yellow,
        20.0
    );
}

#[test]
fn a_bad_thresholds_file_is_an_error_that_names_the_place() {
    let typo = parse("[wear_usde]\nyellow = 1\nred = 2\n", "status.toml").expect_err("typo");
    assert!(
        typo.contains("status.toml") && typo.contains("wear_usde"),
        "{typo}"
    );
    let word = parse("[wear_used]\nyellow = \"high\"\nred = 2\n", "status.toml").expect_err("type");
    assert!(word.contains("line 2"), "{word}");
    let half = parse("[wear_used]\nyellow = 1\n", "status.toml").expect_err("half");
    assert!(half.contains("red"), "{half}");
    let inner = parse(
        "[[drive]]\nwear_used = { yellow = 1, red = 2, blue = 3 }\n",
        "s",
    )
    .expect_err("key");
    assert!(inner.contains("blue"), "{inner}");
    let unbounded = parse("[[filesystem]]\nignore = true\n", "s").expect_err("no mount");
    assert!(unbounded.contains("mount_point"), "{unbounded}");
    assert!(load(Some(std::path::Path::new("/nonexistent/status.toml"))).is_err());
    assert_eq!(
        parse("", "empty").expect("empty is fine"),
        RulesFile::default()
    );
}

#[test]
fn a_drive_is_judged_on_wear_rate_time_left_spare_health_and_age() {
    let rules = load(None).expect("defaults");
    // 20% used at 0.2 points a month: 300 months to 80%.
    let good = status(
        &facts("large12", vec![drive(20.0, 0.2)], vec![fs("/", 500, 300)]),
        None,
        &rules,
        NOW,
    );
    assert_eq!(
        (good.worst, good.red, good.yellow, good.gray),
        (Level::Green, 0, 0, 0),
        "{good:#?}"
    );
    assert_eq!(good.green, 7, "six of the drive, one file system");
    let left = good
        .indicators
        .iter()
        .find(|i| i.id == "time-left")
        .expect("time left");
    assert_eq!(left.text, "more than 10 years to 80% wear");
    assert_eq!(
        left.measured_at.as_deref(),
        Some("2026-12-27T08:00:00-08:00")
    );
    // 60% used at 1.0 a month: 20 months to 80%.
    let worn = status(
        &facts("large12", vec![drive(60.0, 1.0)], vec![]),
        None,
        &rules,
        NOW,
    );
    for id in ["wear-used", "wear-rate", "time-left"] {
        assert_eq!(level(&worn, id, "nvme0"), Level::Yellow, "{id}");
    }
    let left = worn
        .indicators
        .iter()
        .find(|i| i.id == "time-left")
        .expect("time left");
    assert_eq!(
        (left.text.as_str(), left.value),
        ("20 months to 80% wear", Some(20.0))
    );
    assert!(
        left.limits
            .as_deref()
            .is_some_and(|l| l.contains("36") && l.contains("12"))
    );
    // 85% used at 2 a month, spare at the vendor's line, old reading, media errors.
    let mut bad = drive(85.0, 2.0);
    bad.spare_pct = Some(10.0);
    bad.media_errors = Some(3);
    bad.collected_at = "2026-12-01T08:00:00-08:00".to_string();
    let bad = status(&facts("large12", vec![bad], vec![]), None, &rules, NOW);
    for id in [
        "wear-used",
        "wear-rate",
        "time-left",
        "spare",
        "snapshot-age",
    ] {
        assert_eq!(level(&bad, id, "nvme0"), Level::Red, "{id}");
    }
    assert_eq!(level(&bad, "drive-health", "nvme0"), Level::Yellow);
    assert_eq!((bad.worst, exit_code(&bad)), (Level::Red, 2));
    assert_eq!(bad.indicators[0].level, Level::Red, "worst first");
}

#[test]
fn what_is_not_measured_is_gray_with_the_reason_and_never_green() {
    let rules = load(None).expect("defaults");
    let ata = DriveWear {
        device: "/dev/sda".to_string(),
        collected_at: "2026-12-27T08:00:00-08:00".to_string(),
        health: Some("failed".to_string()),
        rate_unknown: Some(
            "needs two wear readings at least a day apart within 30 days; has 1 over 0.0 days"
                .to_string(),
        ),
        ..DriveWear::default()
    };
    let s = status(&facts("large12", vec![ata], vec![]), None, &rules, NOW);
    for id in ["wear-used", "wear-rate", "time-left"] {
        assert_eq!(level(&s, id, "sda"), Level::Gray, "{id}");
    }
    let rate = s
        .indicators
        .iter()
        .find(|i| i.id == "wear-rate")
        .expect("rate");
    assert!(rate.text.contains("has 1 over 0.0 days"), "{}", rate.text);
    assert_eq!(level(&s, "drive-health", "sda"), Level::Red);
    assert!(
        !s.indicators.iter().any(|i| i.id == "spare"),
        "no spare reading, no spare line"
    );
    // Nothing measured at all: gray overall, exit 0 but said so.
    let nothing = status(&facts("max", vec![], vec![]), None, &rules, NOW);
    assert_eq!(
        (nothing.worst, nothing.gray, nothing.green),
        (Level::Gray, 2, 0)
    );
    assert!(
        table(&nothing).starts_with("max: unknown (0 action needed, 0 attention, 0 ok, 2 unknown)")
    );
    assert!(nothing.indicators[0].text.contains("wearctl snapshot"));
}

#[test]
fn free_space_is_judged_by_percent_and_by_bytes() {
    let rules = rules("[[filesystem]]\nmount_point = \"/boot\"\nignore = true\n");
    let systems = vec![
        fs("/", 500, 300),                     // 60%, 300 GiB: green
        fs("/System/Volumes/Data", 1000, 150), // root on macOS: 15% -> yellow
        fs("/data", 4000, 240),                // 6% of 4 TB: yellow by percent
        fs("/big", 4000, 4),                   // 4 GiB left: red
        fs("/scratch", 2000, 18),              // 18 GiB, 0.9%: red by percent, yellow by bytes
        fs("/small", 50, 20),                  // 40% of a small one: bytes rule not applied
        fs("/small-full", 50, 2),              // 4%: red by percent
        fs("/boot", 1, 0),                     // ignored
    ];
    let s = status(
        &facts("max", vec![drive(1.0, 0.0)], systems),
        None,
        &rules,
        NOW,
    );
    let got: Vec<(&str, Level)> = [
        "/",
        "/System/Volumes/Data",
        "/data",
        "/big",
        "/scratch",
        "/small",
        "/small-full",
    ]
    .into_iter()
    .map(|m| {
        (
            m,
            s.indicators.iter().find(|i| i.subject == m).expect(m).level,
        )
    })
    .collect();
    use Level::{Green, Red, Yellow};
    assert_eq!(
        got,
        [
            ("/", Green),
            ("/System/Volumes/Data", Yellow),
            ("/data", Yellow),
            ("/big", Red),
            ("/scratch", Red),
            ("/small", Green),
            ("/small-full", Red)
        ]
    );
    assert!(!s.indicators.iter().any(|i| i.subject == "/boot"));
    let root = s
        .indicators
        .iter()
        .find(|i| i.subject == "/")
        .expect("root");
    assert_eq!(root.text, "60% free (300 GiB of 500 GiB)");
    let small = s
        .indicators
        .iter()
        .find(|i| i.subject == "/small")
        .expect("small");
    assert!(
        !small.limits.as_deref().unwrap_or("").contains("GiB"),
        "{small:?}"
    );
}

#[test]
fn the_text_form_says_each_level_in_a_word_and_the_exit_code_follows() {
    let rules = load(None).expect("defaults");
    let s = status(
        &facts("large12", vec![drive(60.0, 0.1)], vec![fs("/", 500, 300)]),
        None,
        &rules,
        NOW,
    );
    let text = table(&s);
    assert!(
        text.starts_with("large12: ATTENTION (0 action needed, 1 attention, 6 ok, 0 unknown)\n"),
        "{text}"
    );
    let first = text.lines().nth(1).expect("a line");
    assert!(
        first.starts_with("ATTENTION  Wear used") && first.ends_with("60%"),
        "{first}"
    );
    assert!(text.lines().skip(2).all(|l| l.starts_with("ok ")), "{text}");
    assert_eq!(exit_code(&s), 1);
    let fine = status(
        &facts("large12", vec![drive(6.0, 0.1)], vec![fs("/", 500, 300)]),
        None,
        &rules,
        NOW,
    );
    assert_eq!(exit_code(&fine), 0);
    let json = serde_json::to_value(&s).expect("json");
    assert_eq!(
        (
            json["worst"].as_str(),
            json["indicators"][0]["level"].as_str()
        ),
        (Some("yellow"), Some("yellow"))
    );
}

#[test]
fn the_example_thresholds_file_parses_and_equals_the_defaults() {
    let example =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../config/status.toml");
    let loaded = load(Some(&example)).expect("config/status.toml parses");
    assert_eq!(loaded.own, loaded.builtin, "the example shows the defaults");
}

fn checkout(path: &str, build_gib: u64) -> Placement {
    let text = format!("project = \"local/x\"\nnode = \"max\"\npath = \"{path}\"\n");
    let mut placement: Placement = toml::from_str(&text).expect("a placement");
    placement.usage = Some(Usage {
        total_bytes: (build_gib + 1) * GIB,
        source_bytes: GIB,
        git_bytes: 0,
        build_bytes: build_gib * GIB,
    });
    placement
}

#[test]
fn build_output_is_judged_per_file_system_and_advice_goes_with_yellow_and_red() {
    let rules = load(None).expect("defaults");
    let systems = vec![
        fs("/", 500, 300),
        fs("/data", 1000, 600),
        fs("/data/fast", 1000, 900),
    ];
    let report = NodeReport {
        node: "max".to_string(),
        generated_at: None,
        problems: vec![],
        // "/" uses 200 GiB: 120 of it build output, 60%: red.
        // "/data" uses 400: 120, 30%: yellow. "/data/fast" uses
        // 100: 10, the longest mount point wins: green.
        placements: vec![
            checkout("/home/u/a", 100),
            checkout("/home/u/b", 20),
            checkout("/data/c", 120),
            checkout("/data/fast/d", 10),
        ],
    };
    let s = status(
        &facts("max", vec![drive(1.0, 0.0)], systems),
        Some(&report),
        &rules,
        NOW,
    );
    let mut build: Vec<_> = s
        .indicators
        .iter()
        .filter(|i| i.id == "build-output")
        .map(|i| (i.subject.as_str(), i.level))
        .collect();
    build.sort();
    assert_eq!(
        build,
        [
            ("/", Level::Red),
            ("/data", Level::Yellow),
            ("/data/fast", Level::Green)
        ]
    );
    let root = s
        .indicators
        .iter()
        .find(|i| i.id == "build-output" && i.subject == "/")
        .expect("root");
    assert_eq!(
        root.text,
        "60% of used space is build output (120 GiB of 200 GiB)"
    );
    assert!(
        root.advice
            .as_deref()
            .is_some_and(|a| a.contains("Clean the build output"))
    );
    let advised = |i: &catalog_types::Indicator| {
        i.advice.is_some() == matches!(i.level, Level::Yellow | Level::Red)
    };
    assert!(s.indicators.iter().all(advised), "{s:#?}");
    // Without a report there is nothing to say about build output.
    let bare = status(
        &facts("max", vec![], vec![fs("/", 500, 300)]),
        None,
        &rules,
        NOW,
    );
    assert!(!bare.indicators.iter().any(|i| i.id == "build-output"));
}

#[test]
fn reachability_limits_come_from_the_file_and_name_expected_absences() {
    let (limits, expected) = load(None).expect("defaults").reach("max");
    assert_eq!((limits.yellow, limits.red, expected), (10.0, 1440.0, false));
    let rules = rules("[reachability]\nred_minutes = 60\nexpected_offline = [\"max\"]\n");
    assert_eq!(
        rules.reach("max"),
        (
            Limits {
                yellow: 10.0,
                red: 60.0
            },
            true
        )
    );
    assert!(!rules.reach("large12").1);
}
