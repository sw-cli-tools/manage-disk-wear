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
        free_history: Vec::new(),
        label: None,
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
        kind: Some("nvme-ssd".to_string()),
        manufactured: Some("2024-06".to_string()),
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
    let d = rules.drive("large12", None, "/dev/nvme0", None);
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
            .drive("large12", Some("NV1"), "/dev/nvme0", None)
            .wear_used
            .red,
        70.0
    );
    let mac = rules.drive("max", Some("NV1"), "disk0", None);
    assert_eq!((mac.wear_used.yellow, mac.wear_used.red), (30.0, 60.0));
    assert_eq!(
        mac.wear_rate.red, 1.5,
        "what the override leaves out falls back"
    );
    assert_eq!(
        rules
            .drive("large12", Some("NV9"), "/dev/nvme1", None)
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
    assert_eq!(good.green, 8, "seven of the drive, one file system");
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
    // An NVMe drive with one reading: its wear lines are there,
    // the ones that need history gray with the reason.
    let young = DriveWear {
        device: "/dev/nvme1".to_string(),
        collected_at: "2026-12-27T08:00:00-08:00".to_string(),
        kind: Some("nvme-ssd".to_string()),
        wear_pct: Some(1.0),
        rate_unknown: Some(
            "needs two wear readings at least a day apart within 30 days; has 1 over 0.0 days"
                .to_string(),
        ),
        ..DriveWear::default()
    };
    let s = status(&facts("large12", vec![young], vec![]), None, &rules, NOW);
    for id in ["wear-rate", "time-left", "drive-health", "drive-age"] {
        assert_eq!(level(&s, id, "nvme1"), Level::Gray, "{id}");
    }
    let text = |id: &str| {
        s.indicators
            .iter()
            .find(|i| i.id == id)
            .expect(id)
            .text
            .clone()
    };
    assert!(text("wear-rate").contains("has 1 over 0.0 days"));
    assert!(
        text("drive-age").contains("add manufactured ="),
        "{}",
        text("drive-age")
    );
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
        text.starts_with("large12: ATTENTION (0 action needed, 1 attention, 7 ok, 0 unknown)\n"),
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

fn kinds(drive: DriveWear) -> (catalog_types::NodeStatus, Vec<String>) {
    let rules = load(None).expect("defaults");
    let s = status(
        &facts("large12", vec![drive], vec![fs("/", 500, 300)]),
        None,
        &rules,
        NOW,
    );
    let of_drive = s.indicators.iter().filter(|i| i.id != "free-space");
    let ids = of_drive.map(|i| i.id.clone()).collect();
    (s, ids)
}

fn has(ids: &[String], wanted: &[&str]) -> bool {
    let mut got: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut wanted = wanted.to_vec();
    got.sort_unstable();
    wanted.sort_unstable();
    got == wanted
}

#[test]
fn the_indicators_of_a_drive_follow_its_kind() {
    // A hard disk: no wear lines at all; sectors, hours and age.
    let disk = DriveWear {
        device: "/dev/sda".to_string(),
        collected_at: "2026-12-27T08:00:00-08:00".to_string(),
        kind: Some("hard-disk".to_string()),
        health: Some("passed".to_string()),
        reallocated_sectors: Some(0),
        pending_sectors: Some(0),
        uncorrectable_sectors: Some(0),
        error_log_count: Some(0),
        power_on_hours: Some(20_000),
        manufactured: Some("2021-05".to_string()),
        ..DriveWear::default()
    };
    let (s, ids) = kinds(disk.clone());
    assert!(
        has(
            &ids,
            &[
                "drive-health",
                "bad-sectors",
                "drive-age",
                "power-on-hours",
                "snapshot-age"
            ]
        ),
        "{ids:?}"
    );
    assert_eq!((s.worst, s.gray), (Level::Green, 0), "{s:#?}");

    // The same disk, error-free but eleven years old: red on age
    // alone, and on its hours.
    let old = DriveWear {
        manufactured: Some("2015".to_string()),
        power_on_hours: Some(60_243),
        ..disk.clone()
    };
    let (s, _) = kinds(old);
    assert_eq!(level(&s, "drive-health", "sda"), Level::Green);
    assert_eq!(level(&s, "bad-sectors", "sda"), Level::Green);
    assert_eq!(level(&s, "drive-age", "sda"), Level::Red);
    assert_eq!(level(&s, "power-on-hours", "sda"), Level::Red);
    let age = s
        .indicators
        .iter()
        .find(|i| i.id == "drive-age")
        .expect("age");
    assert_eq!(age.text, "12.0 years old (made 2015)");
    assert!(
        age.advice
            .as_deref()
            .is_some_and(|a| a.contains("past its estimated service life"))
    );
    assert_eq!(exit_code(&s), 2);

    // Sector counts: any is yellow, many are red; a logged error
    // is yellow on health.
    let failing = DriveWear {
        reallocated_sectors: Some(3),
        pending_sectors: Some(1),
        error_log_count: Some(4),
        ..disk.clone()
    };
    let (s, _) = kinds(failing);
    assert_eq!(level(&s, "bad-sectors", "sda"), Level::Yellow);
    assert_eq!(level(&s, "drive-health", "sda"), Level::Yellow);
    let sectors = s
        .indicators
        .iter()
        .find(|i| i.id == "bad-sectors")
        .expect("sectors");
    assert_eq!(sectors.text, "3 reallocated, 1 pending, 0 uncorrectable");
    let (s, _) = kinds(DriveWear {
        reallocated_sectors: Some(80),
        ..disk.clone()
    });
    assert_eq!(level(&s, "bad-sectors", "sda"), Level::Red);

    // A SATA SSD: wear is said to be unread, not left out; no
    // power-on hours line; SSD service life (8 and 12 years).
    let ssd = DriveWear {
        kind: Some("sata-ssd".to_string()),
        manufactured: Some("2017-12".to_string()),
        ..disk.clone()
    };
    let (s, ids) = kinds(ssd);
    assert!(
        has(
            &ids,
            &[
                "wear-used",
                "drive-health",
                "bad-sectors",
                "drive-age",
                "snapshot-age"
            ]
        ),
        "{ids:?}"
    );
    assert_eq!(level(&s, "wear-used", "sda"), Level::Gray);
    assert_eq!(
        level(&s, "drive-age", "sda"),
        Level::Yellow,
        "9 years: past 8, short of 12"
    );

    // A drive with no S.M.A.R.T. reading: only what can be said.
    let mute = DriveWear {
        device: "/dev/sdx".to_string(),
        collected_at: "2026-12-27T08:00:00-08:00".to_string(),
        manufactured: Some("2012-01-15".to_string()),
        ..DriveWear::default()
    };
    let (s, ids) = kinds(mute);
    assert!(
        has(&ids, &["drive-health", "drive-age", "snapshot-age"]),
        "{ids:?}"
    );
    assert_eq!(level(&s, "drive-age", "sdx"), Level::Red);
    let health = s
        .indicators
        .iter()
        .find(|i| i.id == "drive-health")
        .expect("health");
    assert_eq!(
        (health.level, health.text.as_str()),
        (Level::Gray, "no S.M.A.R.T. reading from this drive")
    );
}

#[test]
fn unusual_readings_are_yellow_and_say_what_is_odd() {
    let mut odd = drive(20.0, 0.2);
    odd.unexpected = vec!["terabytes written went down, from 50 to 1".to_string()];
    odd.collected_at = "2026-12-29T08:00:00-08:00".to_string();
    let (s, _) = kinds(odd);
    let found: Vec<_> = s
        .indicators
        .iter()
        .filter(|i| i.id == "unexpected")
        .collect();
    assert_eq!(found.len(), 2, "{s:#?}");
    assert!(
        found
            .iter()
            .all(|i| i.level == Level::Yellow && i.advice.is_some())
    );
    assert_eq!(found[0].text, "terabytes written went down, from 50 to 1");
    assert!(
        found[1]
            .text
            .starts_with("the reading is dated in the future")
    );
    assert_eq!(s.worst, Level::Yellow);

    let rules = load(None).expect("defaults");
    let mut wrong = fs("/data", 100, 50);
    wrong.free_bytes = wrong.size_bytes * 2;
    let s = status(&facts("large12", vec![], vec![wrong]), None, &rules, NOW);
    let space = s
        .indicators
        .iter()
        .find(|i| i.subject == "/data")
        .expect("data");
    assert_eq!(
        (space.id.as_str(), space.level),
        ("unexpected", Level::Yellow)
    );
}

#[test]
fn service_life_can_be_set_per_drive() {
    let rules = rules(
        "[service_life.hard_disk]\nyellow = 5\nred = 8\n[[drive]]\nserial = \"KEEP\"\nservice_life = { yellow = 15, red = 20 }\n",
    );
    assert_eq!(
        rules
            .drive("n", None, "/dev/sda", Some("hard-disk"))
            .service_life
            .red,
        8.0
    );
    assert_eq!(
        rules
            .drive("n", None, "/dev/sda", Some("sata-ssd"))
            .service_life
            .red,
        12.0
    );
    assert_eq!(
        rules.drive("n", None, "/dev/sda", None).service_life.red,
        10.0
    );
    assert_eq!(
        rules
            .drive("n", Some("KEEP"), "/dev/sda", Some("hard-disk"))
            .service_life
            .red,
        20.0
    );
}

#[test]
fn a_mac_container_is_one_space_judged_by_its_own_size() {
    // max, 2026-12-27 (ISSUE-12): one 926 GiB APFS container
    // with 46 GiB free, seen as several volumes; and a read-only
    // toolchain image that is always nearly full.
    let apfs = |mount: &str, used_gib: u64| FileSystem {
        mount_point: mount.to_string(),
        device: "/dev/disk3s1".to_string(),
        fs_type: Some("apfs".to_string()),
        size_bytes: 926 * GIB,
        used_bytes: used_gib * GIB,
        free_bytes: 46 * GIB,
        free_history: Vec::new(),
        label: None,
    };
    let mut image = fs(
        "/private/var/run/com.apple.security.cryptexd/mnt/com.apple.MobileAsset.MetalToolchain",
        2,
        0,
    );
    image.fs_type = Some("apfs".to_string());
    let mut other = apfs("/Volumes/backup", 100);
    other.size_bytes = 2000 * GIB;
    other.free_bytes = 1900 * GIB;
    let systems = vec![
        apfs("/", 12),
        apfs("/System/Volumes/Preboot", 7),
        apfs("/System/Volumes/Data", 850),
        apfs("/System/Volumes/VM", 1),
        image,
        other,
    ];
    let rules = load(None).expect("defaults");
    let s = status(&facts("max", vec![], systems), None, &rules, NOW);
    let space: Vec<_> = s
        .indicators
        .iter()
        .filter(|i| i.id == "free-space")
        .map(|i| (i.subject.as_str(), i.level, i.text.as_str()))
        .collect();
    assert_eq!(
        space,
        [
            (
                "/System/Volumes/Data",
                Level::Red,
                "5% free (46 GiB of 926 GiB)"
            ),
            (
                "/Volumes/backup",
                Level::Green,
                "95% free (1.9 TiB of 2.0 TiB)"
            ),
        ]
    );
    // Without a data volume the first of the container stands.
    let s = status(
        &facts(
            "max",
            vec![],
            vec![apfs("/", 12), apfs("/System/Volumes/VM", 1)],
        ),
        None,
        &rules,
        NOW,
    );
    let space: Vec<_> = s
        .indicators
        .iter()
        .filter(|i| i.id == "free-space")
        .collect();
    assert_eq!(space.len(), 1);
    assert_eq!(
        (space[0].subject.as_str(), space[0].level),
        ("/", Level::Red),
        "5% of the container, not 79% of the volume"
    );
}

#[test]
fn a_drive_that_reports_its_temperature_is_judged_on_it() {
    let rules = load(None).expect("defaults");
    let at = |celsius: Option<f64>| {
        let mut d = drive(20.0, 0.2);
        d.temperature_c = celsius;
        let s = status(
            &facts("large12", vec![d], vec![fs("/", 500, 300)]),
            None,
            &rules,
            NOW,
        );
        s.indicators
            .iter()
            .find(|i| i.id == "drive-temperature")
            .map(|i| (i.level, i.text.clone()))
    };
    assert_eq!(at(Some(41.0)), Some((Level::Green, "41 C".to_string())));
    assert_eq!(at(Some(60.0)).map(|l| l.0), Some(Level::Yellow));
    assert_eq!(at(Some(73.0)).map(|l| l.0), Some(Level::Red));
    assert_eq!(at(None), None, "no reading, no line");
}

#[test]
fn indicators_carry_the_history_behind_them_when_there_is_one() {
    let rules = load(None).expect("defaults");
    let point = |day: u32, value: f64| catalog_types::TrendPoint {
        at: format!("2026-12-{day:02}T08:00:00-08:00"),
        value,
    };
    let mut d = drive(20.0, 0.2);
    d.wear_history = vec![point(1, 19.0), point(27, 20.0)];
    d.written_history = vec![point(1, 40.0), point(14, 41.5), point(27, 43.0)];
    let mut root = fs("/", 500, 300);
    root.free_history = vec![point(25, 320.0), point(26, 310.0), point(27, 300.0)];
    let mut lone = fs("/data", 500, 300);
    lone.free_history = vec![point(27, 300.0)];
    let s = status(
        &facts("large12", vec![d], vec![root, lone]),
        None,
        &rules,
        NOW,
    );
    let trend = |id: &str, subject: &str| {
        let found = s
            .indicators
            .iter()
            .find(|i| i.id == id && i.subject.starts_with(subject));
        found.expect("indicator").trend.clone()
    };
    let used = trend("wear-used", "/dev/nvme0").expect("wear trend");
    assert_eq!((used.unit.as_str(), used.points.len()), ("% used", 2));
    let written = trend("wear-rate", "/dev/nvme0").expect("written trend");
    assert_eq!(
        (written.unit.as_str(), written.points.len()),
        ("TB written", 3)
    );
    let free = trend("free-space", "/").expect("free trend");
    assert_eq!(free.unit, "GiB free");
    assert_eq!(free.points.last().map(|p| p.value), Some(300.0));
    assert_eq!(
        trend("free-space", "/data"),
        None,
        "one point is not a trend"
    );
    assert_eq!(trend("time-left", "/dev/nvme0"), None);
}

#[test]
fn storage_lines_carry_the_owners_name_or_say_there_is_none() {
    let rules = load(None).expect("defaults");
    let mut labeled = drive(10.0, 0.1);
    labeled.labels = vec!["scratch".to_string(), "vault".to_string()];
    labeled.device = "/dev/nvme1n1".to_string();
    let mut home = fs("/home", 500, 300);
    home.label = Some("home-2024".to_string());
    let systems = vec![fs("/", 100, 60), home];
    let s = status(
        &facts("large12", vec![drive(10.0, 0.1), labeled], systems),
        None,
        &rules,
        NOW,
    );
    let name = |id: &str, subject: &str| {
        let found = s
            .indicators
            .iter()
            .find(|i| i.id == id && i.subject.starts_with(subject));
        found.and_then(|i| i.name.clone())
    };
    assert_eq!(
        name("wear-used", "/dev/nvme1n1").as_deref(),
        Some("scratch, vault")
    );
    assert_eq!(name("free-space", "/home").as_deref(), Some("home-2024"));
    // No label is said, never left blank or made up.
    let unnamed = s
        .indicators
        .iter()
        .filter(|i| i.name.as_deref() == Some("*no-label*"));
    assert!(unnamed.clone().any(|i| i.id == "wear-used"));
    assert!(
        unnamed
            .clone()
            .any(|i| i.id == "free-space" && i.subject == "/")
    );
    // Every storage line has a name; the text form prints it.
    assert!(s.indicators.iter().all(|i| i.name.is_some()));
    let text = node_status::report::table(&s);
    assert!(text.contains("home-2024"), "{text}");
    assert!(text.contains("*no-label*"), "{text}");
}
