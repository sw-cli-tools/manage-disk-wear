//! GPU facts from fixture output; no test runs a real
//! `nvidia-smi`.

use gpu_facts::command;
use gpu_facts::nvidia::parse;

const GPUS: &str = include_str!("fixtures/gpus.csv");
const APPS: &str = include_str!("fixtures/apps.csv");
const MIB: u64 = 1024 * 1024;

#[test]
fn gpus_and_their_processes_are_read() {
    let facts = parse(GPUS, APPS);
    assert_eq!(facts.source.as_deref(), Some("nvidia-smi"));
    assert_eq!(facts.unavailable, None);
    assert_eq!(facts.gpus.len(), 2);

    let first = &facts.gpus[0];
    assert_eq!(
        (first.index, first.name.as_str()),
        (0, "NVIDIA GeForce RTX 5060 Ti")
    );
    assert_eq!(first.utilization_percent, Some(87));
    assert_eq!(
        (first.memory_used_bytes, first.memory_total_bytes),
        (Some(13250 * MIB), Some(16311 * MIB))
    );
    assert_eq!(
        (first.temperature_c, first.power_watts),
        (Some(71), Some(148.32))
    );
    assert!(first.unsupported.is_empty());
    let processes: Vec<_> = first
        .processes
        .iter()
        .map(|p| (p.pid, p.name.as_str(), p.memory_bytes))
        .collect();
    assert_eq!(
        processes,
        [
            (4242, "/usr/local/bin/llama-server", Some(12980 * MIB)),
            (4300, "python3 serve.py --name a,b", Some(250 * MIB))
        ]
    );

    // What the driver does not report is flagged, not zero.
    let second = &facts.gpus[1];
    assert_eq!(second.power_watts, None);
    assert_eq!(second.unsupported, ["power_watts"]);
    assert_eq!(second.utilization_percent, Some(0), "zero is a value");
    assert_eq!(second.processes[0].memory_bytes, None);

    assert_eq!(facts.problems.len(), 1, "{:?}", facts.problems);
    assert!(facts.problems[0].contains("ghost"));
}

#[test]
fn unreadable_output_is_a_problem_not_a_panic() {
    let facts = parse(
        "garbage\n\n3, Name, With, Comma, GPU-x, 5, 1, 2, 40, 9.5\nx, n, GPU-y, 1, 1, 1, 1, 1\n0, n, , 1, 1, 1, 1, 1\n",
        "one\n,,,\n",
    );
    assert_eq!(facts.gpus.len(), 1, "{facts:?}");
    assert_eq!(facts.gpus[0].name, "Name, With, Comma");
    assert_eq!(facts.gpus[0].index, 3);
    assert_eq!(facts.problems.len(), 5, "{:?}", facts.problems);
    let empty = parse("", "");
    assert!(empty.gpus.is_empty() && empty.problems.is_empty());
    let odd = parse("0, n, GPU-z, [Not Supported], -1, nan, 4e400, [N/A]\n", "");
    assert_eq!(odd.gpus[0].unsupported.len(), 5, "{:?}", odd.gpus[0]);
}

// On a Mac, collect() reads the GPU through macmon instead (tests/apple.rs
// covers that from samples), so this runs elsewhere only: no test
// talks to hardware.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_node_without_nvidia_smi_says_so() {
    let facts = gpu_facts::collect(std::path::Path::new("/nonexistent/nvidia-smi"));
    assert_eq!(facts.source, None);
    assert!(facts.gpus.is_empty());
    let why = facts.unavailable.clone().expect("reason");
    assert!(why.contains("nvidia-smi"), "{why}");
    assert!(command::table(&facts).starts_with("no GPU telemetry on this node"));
}

#[test]
fn the_table_shows_each_gpu_and_what_is_not_available() {
    let table = command::table(&parse(GPUS, APPS));
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(
        lines[0],
        "GPU 0 NVIDIA GeForce RTX 5060 Ti: 87% busy, memory 12.9 GiB of 15.9 GiB, 71 C, 148 W"
    );
    assert!(
        lines[1].contains("4242")
            && lines[1].contains("12.7 GiB")
            && lines[1].ends_with("llama-server"),
        "{table}"
    );
    assert!(lines[3].ends_with("38 C, n/a"), "{table}");
    assert!(
        lines[4].contains("n/a") && lines[4].contains("Xorg"),
        "{table}"
    );
    assert!(lines[5].starts_with("problem:"), "{table}");
}
