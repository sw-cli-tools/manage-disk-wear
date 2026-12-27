//! The launcher runs its program as a child: arguments and output
//! pass through, the child's exit status becomes the launcher's,
//! and stop signals sent to the launcher reach the child.

use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const LAUNCH: &str = env!("CARGO_BIN_EXE_fleet-launch");

#[test]
fn passes_arguments_and_output_through() {
    let out = Command::new(LAUNCH)
        .args(["/bin/echo", "a", "-b", "c d", "--config", "x.toml"])
        .output()
        .expect("run launcher");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "a -b c d --config x.toml\n"
    );
}

#[test]
fn exits_with_the_child_status() {
    let ok = Command::new(LAUNCH)
        .arg("/usr/bin/true")
        .status()
        .expect("run");
    assert_eq!(ok.code(), Some(0));
    let failed = Command::new(LAUNCH)
        .arg("/usr/bin/false")
        .status()
        .expect("run");
    assert_eq!(failed.code(), Some(1));
}

#[test]
fn a_missing_program_is_exit_127_and_named() {
    let missing = "/nonexistent/fleet-launch-test/missing-program";
    let out = Command::new(LAUNCH).arg(missing).output().expect("run");
    assert_eq!(out.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&out.stderr).contains(missing));
}

#[test]
fn no_program_is_a_usage_error() {
    let out = Command::new(LAUNCH).output().expect("run");
    assert_eq!(out.status.code(), Some(2));
}

/// Start `sleep 30` under the launcher, send it `signal`, and
/// return the launcher's exit code and how long it took to stop.
fn stopped_by(signal: libc::c_int) -> (Option<i32>, Duration) {
    let mut launcher = Command::new(LAUNCH)
        .args(["/bin/sleep", "30"])
        .stdin(Stdio::null())
        .spawn()
        .expect("spawn launcher");
    sleep(Duration::from_millis(300));
    let started = Instant::now();
    let pid = libc::pid_t::try_from(launcher.id()).expect("pid fits");
    // SAFETY: kill(2) on a child process this test owns.
    assert_eq!(unsafe { libc::kill(pid, signal) }, 0);
    let deadline = started + Duration::from_secs(10);
    loop {
        if let Some(status) = launcher.try_wait().expect("wait") {
            return (status.code(), started.elapsed());
        }
        if Instant::now() > deadline {
            let _ = launcher.kill();
            panic!("launcher still running 10 s after signal {signal}");
        }
        sleep(Duration::from_millis(20));
    }
}

#[test]
fn sigterm_reaches_the_child() {
    let (code, took) = stopped_by(libc::SIGTERM);
    assert_eq!(code, Some(128 + libc::SIGTERM));
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn sigint_and_sighup_reach_the_child() {
    assert_eq!(stopped_by(libc::SIGINT).0, Some(128 + libc::SIGINT));
    assert_eq!(stopped_by(libc::SIGHUP).0, Some(128 + libc::SIGHUP));
}
