//! Host header: operating system, architecture, kernel, CPUs,
//! installed memory, and uptime. Each value comes from the
//! system's own source; one that cannot be read is `None`.

use std::process::Command;

use catalog_types::HostFacts;

/// The host header of this node.
pub fn host_facts() -> HostFacts {
    let (memory_bytes, uptime_seconds) = memory_and_uptime();
    HostFacts {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        kernel: command_line("uname", &["-sr"]),
        cpus: std::thread::available_parallelism()
            .ok()
            .and_then(|n| u32::try_from(n.get()).ok()),
        memory_bytes,
        uptime_seconds,
    }
}

/// Installed memory in bytes from Linux `/proc/meminfo` text.
pub fn parse_meminfo(text: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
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

/// Installed memory and uptime: from `/proc` on Linux, from
/// `sysctl` elsewhere (macOS).
fn memory_and_uptime() -> (Option<u64>, Option<u64>) {
    #[cfg(target_os = "linux")]
    {
        let memory = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|t| parse_meminfo(&t));
        let uptime = std::fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok())
            .map(|s| s as u64);
        (memory, uptime)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let memory = command_line("sysctl", &["-n", "hw.memsize"]).and_then(|t| t.parse().ok());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let uptime =
            command_line("sysctl", &["-n", "kern.boottime"]).and_then(|t| parse_boottime(&t, now));
        (memory, uptime)
    }
}

/// Trimmed stdout of a command that succeeded with some output.
fn command_line(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}
