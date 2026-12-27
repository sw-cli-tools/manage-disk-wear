//! Command line definition and dispatch: the single entry point
//! that `main` calls.

use std::path::PathBuf;

use clap::{CommandFactory, Parser, Subcommand};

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

/// `wearctl`: S.M.A.R.T. wear snapshots, forecasts, and status.
#[derive(Parser)]
#[command(
    version = VERSION,
    about = "Measure and forecast SSD wear on this host.",
    long_about = "Measure and forecast SSD wear on this host.\n\n\
                  wearctl reads config/fleet.toml for the drives to probe and \
                  config/thresholds.toml for the wear alert and retention \
                  rules, runs smartctl -j per drive, stores one append-only \
                  TOML history per drive serial, and projects the date each \
                  wear threshold is reached."
)]
#[command(after_long_help = include_str!("cli_help.txt"))]
pub struct Cli {
    /// What to do; with none, print help.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// wearctl subcommands.
#[derive(Subcommand)]
pub enum Command {
    /// Probe every configured drive once and print a
    /// docs/<host>/wear-status.md entry to paste in.
    Capture {
        /// Fleet layout for this host (config/fleet-mac.toml on a Mac).
        #[arg(long, default_value = "config/fleet.toml")]
        config: PathBuf,
        /// smartctl binary (looked up on PATH by default).
        #[arg(long, default_value = "smartctl")]
        smartctl: PathBuf,
    },
    /// Probe every configured drive once and append one reading
    /// per drive to the snapshot store.
    #[command(
        long_about = "Probe every configured drive once and append one reading per \
drive to the snapshot store (<store>/<host>-<serial>.toml). Wear rates and the fleet \
console's status are worked out from this history: run it daily. A drive that cannot \
be read is skipped and reported; one with a manufactured date in the fleet layout is \
still stored, without S.M.A.R.T. fields, so its age can be judged.\n\n\
Exit status: 0 every drive stored with its reading, 1 some were skipped or stored \
without one, 2 the configuration did not load."
    )]
    Snapshot {
        /// Fleet layout for this host (config/fleet-mac.toml on a Mac).
        #[arg(long, default_value = "config/fleet.toml")]
        config: PathBuf,
        /// smartctl binary (looked up on PATH by default).
        #[arg(long, default_value = "smartctl")]
        smartctl: PathBuf,
        /// The snapshot store directory.
        #[arg(long, default_value = "snapshots")]
        store: PathBuf,
    },
}

/// Parse arguments and run. Returns the process exit code.
pub fn run() -> i32 {
    match Cli::parse().command {
        Some(Command::Capture { config, smartctl }) => crate::capture::run(&config, &smartctl),
        Some(Command::Snapshot {
            config,
            smartctl,
            store,
        }) => crate::snapshot::run(&config, &smartctl, &store),
        None => {
            // `forecast`, `status`, and `prune` arrive
            // with the wearctl-cli step (docs/plan.md).
            Cli::command().print_help().map_or(2, |()| 0)
        }
    }
}
