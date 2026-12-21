//! Spawns smartctl for one configured device: explicit argument
//! arrays (never a shell) and typed failures that keep whatever
//! output came back -- smartctl exits nonzero in several cases
//! that still print valid JSON.

use std::path::Path;
use std::process::Command;

use wear_store::config::DeviceConfig;

/// Why a probe failed; `stdout` and `stderr` are always preserved.
#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    /// The smartctl binary could not be executed at all.
    #[error("failed to run {smartctl}: {source}")]
    Spawn {
        /// The binary path that failed.
        smartctl: String,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// smartctl ran and exited nonzero; the JSON it printed (if
    /// any) is kept for the caller to use.
    #[error("smartctl exited with {exit} for {device}")]
    Failed {
        /// Device that was probed.
        device: String,
        /// The nonzero exit code (or -1 if killed by a signal).
        exit: i32,
        /// Whatever smartctl wrote to stdout.
        stdout: String,
        /// Whatever smartctl wrote to stderr.
        stderr: String,
    },
}

/// Probe one device: `smartctl -x -j DEVICE [extra args...]`.
/// Returns stdout on exit 0; any nonzero exit is a `ProbeError`
/// that still carries the full stdout and stderr.
pub fn run(smartctl: &Path, device: &DeviceConfig) -> Result<String, ProbeError> {
    let output = Command::new(smartctl)
        .args(build_args(device))
        .output()
        .map_err(|source| ProbeError::Spawn {
            smartctl: smartctl.display().to_string(),
            source,
        })?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let exit = output.status.code().unwrap_or(-1);
    if exit == 0 {
        Ok(stdout)
    } else {
        Err(ProbeError::Failed {
            device: device.path.clone(),
            exit,
            stdout,
            stderr,
        })
    }
}

/// `-x -j DEVICE` plus the per-device extra arguments (bridge
/// hints such as `-d sat`) from the fleet configuration.
fn build_args(device: &DeviceConfig) -> Vec<String> {
    let mut args = vec!["-x".to_owned(), "-j".to_owned(), device.path.clone()];
    args.extend(device.extra_args.iter().cloned());
    args
}

/// The JSON a nonzero exit still delivered, when it is usable.
///
/// smartctl's exit status is a bit mask. Bits 0 (command line did
/// not parse) and 1 (device open failed) mean there is no data.
/// Bit 2 (some command failed: macOS refuses the NVMe error log,
/// SAS drives reject ATA-only commands) and the health bits 3-7
/// still come with complete JSON, so the output is kept.
pub fn usable_output(err: &ProbeError) -> Option<&str> {
    match err {
        ProbeError::Failed { exit, stdout, .. }
            if *exit > 0 && exit & 0b11 == 0 && !stdout.trim().is_empty() =>
        {
            Some(stdout)
        }
        _ => None,
    }
}
