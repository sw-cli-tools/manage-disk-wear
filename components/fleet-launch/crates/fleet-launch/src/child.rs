//! Spawning the child, forwarding signals, and its exit status.
//!
//! The child is spawned, never exec'd: the launcher must stay the
//! process the supervisor started, because macOS attributes Local
//! Network permission to that process for the whole chain.

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::thread;

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

/// Signals passed on to the child: a supervisor's stop (SIGTERM),
/// Ctrl-C (SIGINT), and a hangup (SIGHUP).
pub const FORWARDED: [i32; 3] = [SIGTERM, SIGINT, SIGHUP];

/// Why the child could not be run.
#[derive(Debug)]
pub enum LaunchError {
    /// The program does not exist (exit 127).
    Missing(PathBuf),
    /// The handlers or the spawn failed for another reason (exit 126).
    Spawn(PathBuf, io::Error),
}

impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(path) => write!(f, "{}: no such program", path.display()),
            Self::Spawn(path, err) => write!(f, "{}: cannot start: {err}", path.display()),
        }
    }
}

impl LaunchError {
    /// The exit status for this error, as a shell would give it.
    pub fn code(&self) -> i32 {
        match self {
            Self::Missing(_) => 127,
            Self::Spawn(..) => 126,
        }
    }
}

/// Run `program` with `args` as a child, forward [`FORWARDED`]
/// signals to it until it exits, and return its exit code.
pub fn launch(program: &Path, args: &[OsString]) -> Result<i32, LaunchError> {
    // Handlers first, so a stop that arrives during the spawn is
    // forwarded rather than ending the launcher alone.
    let mut signals =
        Signals::new(FORWARDED).map_err(|e| LaunchError::Spawn(program.to_path_buf(), e))?;
    let mut child = Command::new(program).args(args).spawn().map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            LaunchError::Missing(program.to_path_buf())
        } else {
            LaunchError::Spawn(program.to_path_buf(), e)
        }
    })?;
    let pid = libc::pid_t::try_from(child.id()).unwrap_or(0);
    let handle = signals.handle();
    let forwarder = thread::spawn(move || {
        for signal in signals.forever() {
            forward(pid, signal);
        }
    });
    let status = child.wait();
    handle.close();
    let _ = forwarder.join();
    status
        .map(exit_code)
        .map_err(|e| LaunchError::Spawn(program.to_path_buf(), e))
}

/// Send `signal` to the child `pid`; a child that is already gone
/// is not an error.
fn forward(pid: libc::pid_t, signal: i32) {
    if pid > 0 {
        // SAFETY: kill(2) takes plain integers and touches no
        // memory; `pid` is our own child, not yet reaped.
        unsafe {
            libc::kill(pid, signal);
        }
    }
}

/// The child's exit code, or 128 plus the signal that ended it.
pub fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .or_else(|| status.signal().map(|s| 128 + s))
        .unwrap_or(1)
}
