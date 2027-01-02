//! The indicators of the moment, from hand-built facts.

use catalog_types::{HostFacts, Level, NodeStatus};
use gpu_facts::{Gpu, GpuFacts};
use host_status::{Now, with};
use model_serve::status::{ServerStatus, State};
use node_status::rules::{Rules, load, parse};

const GIB: u64 = 1024 * 1024 * 1024;
const NOW: i64 = 1_798_400_000;

fn empty() -> NodeStatus {
    NodeStatus {
        node: "large12".to_string(),
        generated_at: "2026-12-27T12:00:00-08:00".to_string(),
        worst: Level::Gray,
        red: 0,
        yellow: 0,
        green: 0,
        gray: 0,
        indicators: Vec::new(),
    }
}

fn host(available_gib: u64, swap_used_gib: u64, load: [f64; 3]) -> HostFacts {
    HostFacts {
        os: "linux".to_string(),
        cpus: Some(8),
        memory_bytes: Some(64 * GIB),
        memory_available_bytes: Some(available_gib * GIB),
        swap_total_bytes: Some(8 * GIB),
        swap_used_bytes: Some(swap_used_gib * GIB),
        load: Some(load),
        ..HostFacts::default()
    }
}

fn judged(now: &Now, rules: &Rules) -> Vec<(String, String, Level, String)> {
    let status = with(empty(), now, rules);
    let line =
        |i: &catalog_types::Indicator| (i.id.clone(), i.subject.clone(), i.level, i.text.clone());
    status.indicators.iter().map(line).collect()
}

fn level(found: &[(String, String, Level, String)], id: &str) -> Level {
    found
        .iter()
        .find(|f| f.0 == id)
        .map(|f| f.2)
        .unwrap_or_else(|| panic!("no {id} in {found:?}"))
}

#[test]
fn memory_swap_and_load_are_judged_by_the_thresholds() {
    let rules = load(None).expect("defaults");
    let calm = host(32, 0, [0.8, 0.7, 0.6]);
    let found = judged(
        &Now {
            host: Some(&calm),
            ..Now::default()
        },
        &rules,
    );
    assert_eq!(
        found,
        [
            (
                "memory".into(),
                "host".into(),
                Level::Green,
                "50% available (32.0 of 64.0 GiB)".into()
            ),
            (
                "swap".into(),
                "host".into(),
                Level::Green,
                "0% in use (0.0 of 8.0 GiB)".into()
            ),
            (
                "load".into(),
                "host".into(),
                Level::Green,
                "0.10 per CPU (load 0.80 on 8 CPUs; 0.07 per CPU over 15 minutes)".into()
            ),
        ]
    );
    // 15% available is on the limit: yellow. A burst of load is
    // yellow, never red; swap half used is yellow.
    let busy = host(9, 4, [20.0, 6.0, 3.0]);
    let found = judged(
        &Now {
            host: Some(&busy),
            ..Now::default()
        },
        &rules,
    );
    for id in ["memory", "swap", "load"] {
        assert_eq!(level(&found, id), Level::Yellow, "{id}");
    }
    // Red: under 5% memory, swap nearly full, load that stayed.
    let stuck = host(2, 8, [20.0, 18.0, 17.0]);
    let status = with(
        empty(),
        &Now {
            host: Some(&stuck),
            ..Now::default()
        },
        &rules,
    );
    assert_eq!((status.red, status.worst), (3, Level::Red));
    assert!(
        status
            .indicators
            .iter()
            .all(|i| i.advice.is_some() && i.limits.is_some())
    );
    assert_eq!(
        status.indicators[0].measured_at.as_deref(),
        Some("2026-12-27T12:00:00-08:00")
    );

    // The node's own thresholds file wins over the defaults.
    let own = parse("[memory]\nyellow = 60\nred = 55\n", "t").expect("parses");
    let rules = Rules { own, ..rules };
    let found = judged(
        &Now {
            host: Some(&calm),
            ..Now::default()
        },
        &rules,
    );
    assert_eq!(level(&found, "memory"), Level::Red);
}

#[test]
fn what_a_host_does_not_report_is_gray_and_no_swap_is_no_line() {
    let rules = load(None).expect("defaults");
    let mac = HostFacts {
        os: "macos".to_string(),
        cpus: Some(10),
        memory_bytes: Some(32 * GIB),
        swap_total_bytes: Some(0),
        swap_used_bytes: Some(0),
        load: Some([1.82, 1.71, 1.65]),
        ..HostFacts::default()
    };
    let found = judged(
        &Now {
            host: Some(&mac),
            ..Now::default()
        },
        &rules,
    );
    let ids: Vec<&str> = found.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(
        ids,
        ["load", "memory"],
        "green first, gray last; no swap line"
    );
    assert_eq!(found[1].2, Level::Gray);
    assert_eq!(found[1].3, "available memory is not read on macOS yet");
    let bare = HostFacts::default();
    let found = judged(
        &Now {
            host: Some(&bare),
            ..Now::default()
        },
        &rules,
    );
    assert!(found.iter().all(|f| f.2 == Level::Gray), "{found:?}");
    assert!(
        judged(&Now::default(), &rules).is_empty(),
        "nothing looked at, nothing said"
    );
}

#[test]
fn each_gpu_is_judged_on_memory_free_and_temperature() {
    let rules = load(None).expect("defaults");
    let gpu = |index, used_gib: u64, celsius| Gpu {
        index,
        name: "RTX 3090".to_string(),
        memory_used_bytes: Some(used_gib * GIB),
        memory_total_bytes: Some(24 * GIB),
        temperature_c: celsius,
        ..Gpu::default()
    };
    let facts = GpuFacts {
        gpus: vec![gpu(0, 6, Some(55)), gpu(1, 22, Some(84)), gpu(2, 24, None)],
        ..GpuFacts::default()
    };
    let found = judged(
        &Now {
            gpu: Some(&facts),
            ..Now::default()
        },
        &rules,
    );
    let of = |id: &str, n: u32| {
        let subject = format!("GPU {n} (RTX 3090)");
        found
            .iter()
            .find(|f| f.0 == id && f.1 == subject)
            .expect("line")
            .clone()
    };
    assert_eq!(of("gpu-memory", 0).2, Level::Green);
    assert_eq!(of("gpu-memory", 0).3, "75% free (6.0 of 24.0 GiB in use)");
    assert_eq!(of("gpu-temperature", 0).2, Level::Green);
    assert_eq!(of("gpu-memory", 1).2, Level::Yellow, "8% free");
    assert_eq!(of("gpu-temperature", 1).2, Level::Yellow);
    assert_eq!(of("gpu-memory", 2).2, Level::Red, "0% free");
    assert_eq!(of("gpu-temperature", 2).2, Level::Gray);
    // No GPU source: no lines, not gray ones.
    let none = GpuFacts {
        unavailable: Some("nvidia-smi not found".into()),
        ..GpuFacts::default()
    };
    assert!(
        judged(
            &Now {
                gpu: Some(&none),
                ..Now::default()
            },
            &rules
        )
        .is_empty()
    );
}

#[test]
fn a_failing_model_server_is_flagged_and_a_stopped_one_is_not_listed() {
    let rules = load(None).expect("defaults");
    let server = |name: &str, state, pid, detail: Option<&str>| ServerStatus {
        name: name.to_string(),
        session: format!("srv-{name}"),
        state,
        pid,
        detail: detail.map(str::to_string),
        model: None,
        port: None,
        uptime_seconds: None,
        memory_bytes: None,
        gpu_memory_bytes: None,
        expected_memory_bytes: None,
    };
    let servers = [
        server(
            "ended",
            State::Failing,
            None,
            Some("its program ended with status 1"),
        ),
        server(
            "silent",
            State::Failing,
            Some(4242),
            Some("connection refused"),
        ),
        server("good", State::Healthy, Some(4243), None),
        server(
            "warming",
            State::Starting,
            Some(4244),
            Some("connection refused"),
        ),
        server("off", State::Stopped, None, None),
    ];
    let found = judged(
        &Now {
            servers: &servers,
            ..Now::default()
        },
        &rules,
    );
    let seen: Vec<(&str, Level)> = found.iter().map(|f| (f.1.as_str(), f.2)).collect();
    assert_eq!(
        seen,
        [
            ("ended", Level::Red),
            ("silent", Level::Yellow),
            ("good", Level::Green),
            ("warming", Level::Green)
        ]
    );
    assert_eq!(found[0].3, "failing: its program ended with status 1");
}

#[test]
fn a_certificate_is_judged_by_the_days_it_has_left() {
    let rules = load(None).expect("defaults");
    let day = 86_400;
    let at = |end: Result<i64, String>| {
        let found = judged(
            &Now {
                cert_not_after: Some(&end),
                now_unix: NOW,
                ..Now::default()
            },
            &rules,
        );
        (found[0].2, found[0].3.clone())
    };
    assert_eq!(
        at(Ok(NOW + 200 * day)),
        (Level::Green, "expires in 200 days".to_string())
    );
    assert_eq!(at(Ok(NOW + 30 * day)).0, Level::Yellow, "on the limit");
    assert_eq!(at(Ok(NOW + 5 * day)).0, Level::Red);
    assert_eq!(
        at(Ok(NOW + 3600)),
        (Level::Red, "expires within a day".to_string())
    );
    assert_eq!(
        at(Ok(NOW - 3 * day)),
        (Level::Red, "expired 3 days ago".to_string())
    );
    assert_eq!(
        at(Err("cannot read it".to_string())),
        (Level::Gray, "cannot read it".to_string())
    );
    assert!(
        judged(
            &Now {
                now_unix: NOW,
                ..Now::default()
            },
            &rules
        )
        .is_empty(),
        "no TLS, no line"
    );
}

#[test]
fn added_indicators_are_sorted_and_counted_with_the_rest() {
    let rules = load(None).expect("defaults");
    let mut status = empty();
    let green = node_status::judge::measured(
        "free-space",
        "Free space",
        "/",
        Level::Green,
        60.0,
        "60% free".into(),
    );
    status.indicators.push(green);
    (status.green, status.worst) = (1, Level::Green);
    let stuck = host(2, 0, [0.1, 0.1, 0.1]);
    let out = with(
        status,
        &Now {
            host: Some(&stuck),
            ..Now::default()
        },
        &rules,
    );
    let order: Vec<&str> = out.indicators.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(order, ["memory", "free-space", "swap", "load"]);
    assert_eq!(
        (out.red, out.yellow, out.green, out.gray, out.worst),
        (1, 0, 3, 0, Level::Red)
    );
}

#[test]
fn swap_is_green_unused_yellow_up_to_half_red_above_half() {
    let rules = load(None).expect("defaults");
    let swap_level = |used_gib: u64| {
        let h = host(32, used_gib, [0.8, 0.7, 0.6]);
        let found = judged(
            &Now {
                host: Some(&h),
                ..Now::default()
            },
            &rules,
        );
        level(&found, "swap")
    };
    assert_eq!(swap_level(0), Level::Green, "no swap used");
    assert_eq!(swap_level(1), Level::Yellow, "some swap used");
    assert_eq!(
        swap_level(4),
        Level::Yellow,
        "exactly half is still up to half"
    );
    assert_eq!(swap_level(5), Level::Red, "more than half");
}

#[test]
fn a_mac_using_a_little_swap_is_yellow() {
    let rules = load(None).expect("defaults");
    let mac = HostFacts {
        os: "macos".into(),
        swap_total_bytes: Some(2 * GIB),
        swap_used_bytes: Some(GIB / 100),
        ..HostFacts::default()
    };
    let found = judged(
        &Now {
            host: Some(&mac),
            ..Now::default()
        },
        &rules,
    );
    assert_eq!(level(&found, "swap"), Level::Yellow);
}
