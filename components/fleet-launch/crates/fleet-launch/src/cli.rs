//! Command line definition: the single entry point that `main`
//! calls.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::Parser;

use crate::child;

/// Full `-V` / `--version` block: version, copyright, license,
/// repository, then build information from `build.rs`.
const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    "\nCopyright (c) 2026 Michael A Wright\n",
    "License: ",
    env!("CARGO_PKG_LICENSE"),
    "\nRepository: ",
    env!("CARGO_PKG_REPOSITORY"),
    "\n\nBuild Information:\n  Host: ",
    env!("BUILD_HOST"),
    "\n  Commit: ",
    env!("GIT_HASH"),
    "\n  Timestamp: ",
    env!("BUILD_TIMESTAMP"),
);

/// `fleet-launch PROGRAM [ARGS...]`.
#[derive(Parser)]
#[command(
    version = VERSION,
    about = "Run a program as a child, forwarding stop signals and its exit status.",
    long_about = "Run a program as a child, forwarding stop signals and its exit status.\n\n\
                  fleet-launch starts PROGRAM with ARGS as its child process and stays \
                  its parent until it exits. SIGTERM, SIGINT and SIGHUP sent to \
                  fleet-launch are passed on to the child. fleet-launch exits with the \
                  child's exit code, or 128 plus the signal that ended it."
)]
#[command(after_long_help = include_str!("cli_help.txt"))]
pub struct Cli {
    /// The program to run, for example ~/fleetctl/current/fleetctl.
    pub program: PathBuf,
    /// Arguments passed to the program unchanged, flags included.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub args: Vec<OsString>,
}

/// Parse the command line, run the child, and return the exit code.
pub fn run() -> i32 {
    let cli = Cli::parse();
    match child::launch(&cli.program, &cli.args) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("fleet-launch: {err}");
            err.code()
        }
    }
}
