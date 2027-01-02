//! Host header: operating system, architecture, kernel, CPUs,
//! memory, swap, load, and uptime. Each value comes from the
//! system's own source; one that cannot be read is `None`.

use std::process::Command;

use catalog_types::HostFacts;

/// The host header of this node, with its memory, swap and load
/// as they are now.
pub fn host_facts() -> HostFacts {
    HostFacts {
        build: self_update::version::running(),
        compat: Some(self_update::version::COMPAT),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        kernel: command_line("uname", &["-sr"]),
        cpus: std::thread::available_parallelism()
            .ok()
            .and_then(|n| u32::try_from(n.get()).ok()),
        ..measured()
    }
}

/// The bytes of one line of Linux `/proc/meminfo` text, by its
/// key (`MemTotal`, `MemAvailable`, `SwapTotal`, `SwapFree`).
pub fn parse_meminfo(text: &str, key: &str) -> Option<u64> {
    let line = text.lines().find(|l| {
        l.strip_prefix(key)
            .is_some_and(|rest| rest.starts_with(':'))
    })?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib * 1024)
}

/// Seconds since boot from macOS `sysctl -n kern.boottime` text
/// (`{ sec = 1766700000, usec = 0 } ...`) and the current Unix
/// time.
pub fn parse_boottime(text: &str, now_unix: u64) -> Option<u64> {
    let (_, rest) = text.split_once("sec = ")?;
    let boot: u64 = rest.split(',').next()?.trim().parse().ok()?;
    now_unix.checked_sub(boot)
}

/// What is measured, not named: memory, swap, load and uptime,
/// from `/proc` on Linux and from `sysctl` elsewhere (macOS,
/// where available memory is not read: it is left unknown).
fn measured() -> HostFacts {
    #[cfg(target_os = "linux")]
    {
        let read = |path: &str| std::fs::read_to_string(path).ok();
        let meminfo = read("/proc/meminfo").unwrap_or_default();
        let of = |key: &str| parse_meminfo(&meminfo, key);
        let swap = of("SwapTotal").zip(of("SwapFree"));
        HostFacts {
            memory_bytes: of("MemTotal"),
            memory_available_bytes: of("MemAvailable"),
            swap_total_bytes: swap.map(|(total, _)| total),
            swap_used_bytes: swap.map(|(total, free)| total.saturating_sub(free)),
            load: read("/proc/loadavg").and_then(|t| crate::facts::parse_load(&t)),
            uptime_seconds: read("/proc/uptime")
                .and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok())
                .map(|s| s as u64),
            ..HostFacts::default()
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let sysctl = |name: &str| command_line("sysctl", &["-n", name]);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let swap = sysctl("vm.swapusage").and_then(|t| crate::facts::parse_swapusage(&t));
        HostFacts {
            memory_bytes: sysctl("hw.memsize").and_then(|t| t.parse().ok()),
            swap_total_bytes: swap.map(|(total, _)| total),
            swap_used_bytes: swap.map(|(_, used)| used),
            load: sysctl("vm.loadavg").and_then(|t| crate::facts::parse_load(&t)),
            uptime_seconds: sysctl("kern.boottime").and_then(|t| parse_boottime(&t, now)),
            ..HostFacts::default()
        }
    }
}

/// Trimmed stdout of a command that succeeded with some output.
fn command_line(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}
