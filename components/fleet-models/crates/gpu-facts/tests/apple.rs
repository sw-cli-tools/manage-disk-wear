//! Apple silicon GPU telemetry (GPU-2) from committed samples of
//! `macmon pipe` and `ioreg` taken on max (M1 Max).

use gpu_facts::apple::{busy, parse_ioreg, parse_macmon};

const MACMON: &str = include_str!("fixtures/macmon-pipe.json");
const IOREG_A: &str = include_str!("fixtures/ioreg-a.txt");
const IOREG_B: &str = include_str!("fixtures/ioreg-b.txt");

#[test]
fn macmon_gives_the_gpu_as_a_whole() {
    let gpu = parse_macmon(MACMON).expect("the sample parses");
    assert_eq!(gpu.name, "Apple M1 Max (32-core GPU)");
    assert_eq!(gpu.utilization_percent, Some(15));
    assert_eq!(gpu.temperature_c, Some(53));
    let watts = gpu.power_watts.expect("power is reported");
    assert!((watts - 0.515).abs() < 0.001);
}

#[test]
fn macmon_leaves_memory_to_the_registry_and_metal() {
    // macmon has no GPU memory figure; collect() takes the use from
    // ioreg and the limit from Metal, and flags what it cannot get.
    let gpu = parse_macmon(MACMON).expect("the sample parses");
    assert_eq!(gpu.memory_used_bytes, None);
    assert_eq!(gpu.memory_total_bytes, None);
    assert!(!gpu.unsupported.iter().any(|f| f.starts_with("memory")));
    assert!(gpu.unsupported.iter().any(|f| f == "uuid"));
}

#[test]
fn the_registry_gives_the_gpu_memory_allocated() {
    // "Alloc system memory" holds a loaded model even when it is idle;
    // "In use system memory" counts only what running work touches.
    assert_eq!(parse_ioreg(IOREG_A).memory_used, Some(27_690_008_576));
    assert_eq!(parse_ioreg(IOREG_B).memory_used, Some(27_689_009_152));
    assert_eq!(parse_ioreg("").memory_used, None);
}

#[test]
fn a_missing_field_is_unsupported_and_bad_output_is_an_error() {
    let gpu = parse_macmon(r#"{"gpu_usage":[388,0.5]}"#).expect("parses");
    assert_eq!(gpu.utilization_percent, Some(50));
    assert_eq!(gpu.power_watts, None);
    assert!(gpu.unsupported.iter().any(|f| f == "power"));
    assert!(gpu.unsupported.iter().any(|f| f == "temperature"));
    assert!(gpu.unsupported.iter().any(|f| f == "name"));
    assert!(parse_macmon("").is_err());
    assert!(parse_macmon("not json").is_err());
}

#[test]
fn ioreg_sums_gpu_time_per_process() {
    let clients = parse_ioreg(IOREG_A).clients;
    assert_eq!(clients.get(&482), Some(&("runningboardd".to_string(), 0)));
    // WindowServer holds two clients; their times add up.
    assert_eq!(
        clients.get(&475),
        Some(&("WindowServer".to_string(), 20_547_903_430_375 + 17_461_416))
    );
    assert!(parse_ioreg("garbage\n+-o nothing here").clients.is_empty());
}

#[test]
fn busy_processes_are_those_whose_gpu_time_grew() {
    let before = parse_ioreg(IOREG_A).clients;
    let after = parse_ioreg(IOREG_B).clients;
    // The two samples were about one second apart.
    let procs = busy(&before, &after, 1_000_000_000);
    assert_eq!(procs.len(), 1, "{procs:?}");
    assert_eq!(procs[0].pid, 475);
    assert_eq!(procs[0].name, "WindowServer");
    assert_eq!(procs[0].memory_bytes, None);
    let pct = procs[0].busy_percent.expect("a share is given");
    assert!((pct - 0.917).abs() < 0.001, "{pct}");
}

#[test]
fn a_process_seen_only_once_has_no_baseline_and_is_left_out() {
    let after = parse_ioreg(IOREG_B).clients;
    assert!(busy(&Default::default(), &after, 1_000_000_000).is_empty());
    assert!(busy(&after, &after, 0).is_empty());
}
