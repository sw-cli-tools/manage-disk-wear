//! Command line definition and dispatch: the single entry point
//! that `main` calls.

use std::path::PathBuf;

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};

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

/// `fleetctl`: what is checked out on this node, how big it is,
/// and what the node's file systems and drives look like.
#[derive(Parser)]
#[command(
    version = VERSION,
    about = "Projects, sagas, and disk usage on this node.",
    long_about = "Projects, sagas, and disk usage on this node.\n\n\
                  fleetctl reads config/node.toml for the directories that \
                  hold project checkouts, finds every git repository under \
                  them, and reports its git state, agentrail saga and step, \
                  and on-disk size split into source, .git, and build output."
)]
#[command(after_long_help = include_str!("cli_help.txt"))]
pub struct Cli {
    /// What to do; with none, print help.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// fleetctl subcommands.
#[derive(Subcommand)]
pub enum Command {
    /// Scan this node and print one row per project checkout.
    Projects {
        /// Node configuration for this host.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Human)]
        format: Format,
        /// git binary (looked up on PATH by default).
        #[arg(long, default_value = "git")]
        git: PathBuf,
    },
    /// Print this node's host header, file systems, and drive wear.
    System {
        /// Node configuration for this host.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Human)]
        format: Format,
        /// df binary (looked up on PATH by default).
        #[arg(long, default_value = "df")]
        df: PathBuf,
    },
    /// Run the node manager: serve this node's read-only JSON API.
    Serve {
        /// Node configuration for this host.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// git binary (looked up on PATH by default).
        #[arg(long, default_value = "git")]
        git: PathBuf,
        /// df binary (looked up on PATH by default).
        #[arg(long, default_value = "df")]
        df: PathBuf,
    },
}

/// Output formats of report-printing subcommands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Aligned table for a terminal.
    Human,
    /// The `NodeReport` as TOML.
    Toml,
    /// The `NodeReport` as JSON.
    Json,
}

/// Parse arguments and run. Returns the process exit code.
pub fn run() -> i32 {
    match Cli::parse().command {
        Some(Command::Projects {
            config,
            format,
            git,
        }) => crate::projects::run(&config, format, &git),
        Some(Command::System { config, format, df }) => crate::system::run(&config, format, &df),
        Some(Command::Serve { config, git, df }) => {
            node_api::run(&config, node_api::state::Tools { git, df })
        }
        None => Cli::command().print_help().map_or(2, |()| 0),
    }
}
