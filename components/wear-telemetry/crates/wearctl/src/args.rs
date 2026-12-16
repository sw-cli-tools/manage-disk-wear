//! Command line definition.

use clap::Parser;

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
pub struct Cli {}
