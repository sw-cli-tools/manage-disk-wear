//! Command dispatch: the single entry point that `main` calls.

use crate::args::Cli;
use clap::Parser;

/// Parse arguments and run. Returns the process exit code.
pub fn run() -> i32 {
    let _cli = Cli::parse();
    // The `snapshot`, `forecast`, `status`, and `prune`
    // subcommands arrive in Saga 1 step 5 (`docs/plan.md`).
    0
}
