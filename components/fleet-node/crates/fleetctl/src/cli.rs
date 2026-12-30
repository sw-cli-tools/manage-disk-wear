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
        /// Row order of the human table and the reports.
        #[arg(long, value_enum, default_value_t = Sort::Path)]
        sort: Sort,
    },
    /// Remove rebuildable build output from one checkout (dry run
    /// unless --confirm names it).
    Clean {
        /// The checkout to clean; must be under the scan roots.
        checkout: PathBuf,
        /// How much to remove.
        #[arg(long, value_enum)]
        level: CleanLevel,
        /// Delete for real: the checkout's directory name.
        #[arg(long, value_name = "NAME")]
        confirm: Option<String>,
        /// Node configuration for this host.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Human)]
        format: Format,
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
    /// Update this node from its checkout: refuse on uncommitted
    /// changes or a pull that is not a fast-forward, build, stage the
    /// new fleetctl beside the running one and make it current.
    Update {
        /// Node configuration for this host (needs an `[update]` section).
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// git binary (looked up on PATH by default).
        #[arg(long, default_value = "git")]
        git: PathBuf,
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
    /// List this node's tmux sessions and the agent of each.
    Sessions {
        /// Path to the node configuration.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
    },
    /// Declare the agent CLI and model a tmux session works with.
    Declare {
        /// Path to the node configuration.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// The tmux session; default: the one this command runs in.
        #[arg(long)]
        session: Option<String>,
        /// Agent CLI: claude, codex, antigravity, opencode, ...
        #[arg(long)]
        agent: Option<String>,
        /// Model name.
        #[arg(long)]
        model: Option<String>,
        /// Who serves the model (a cloud provider, a local server).
        #[arg(long)]
        provider: Option<String>,
        /// Where the model runs: cloud, or a fleet node name.
        #[arg(long)]
        runs_on: Option<String>,
        /// Free text.
        #[arg(long)]
        note: Option<String>,
    },
    /// List the models downloaded on this node, largest first.
    Models {
        /// Path to the node configuration.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
    },
    /// Print this node's GPUs: load, memory, temperature, power.
    Gpu {
        /// Path to the node configuration.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
    },
    /// Show this node's status indicators: drive wear, wear rate,
    /// time left, free space; each ok, ATTENTION, ACTION or
    /// unknown by the thresholds.
    #[command(
        long_about = "Show this node's status indicators: memory, swap, load, GPUs, model servers \
and the TLS certificate as they are now, and for each drive the wear \
used, the wear rate per month, the time left at that rate, spare blocks, health and \
the age of the reading; for each file system the free space. Each is judged ok \
(green), ATTENTION (yellow) or ACTION (red) by the thresholds in the file named by \
[status] thresholds in the node configuration (config/status.toml shows the \
defaults), or is unknown (gray) with the reason when it is not measured.\n\n\
Exit status: 0 nothing needs attention, 1 something is yellow, 2 something is red, \
3 the configuration or the thresholds did not load."
    )]
    Status {
        /// Path to the node configuration.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
        /// The `df` binary.
        #[arg(long, default_value = "df")]
        df: PathBuf,
    },
    /// List this node's model servers and the state of each.
    Servers {
        /// Path to the node configuration.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
    },
    /// Start or stop one of this node's model servers.
    Server {
        /// What to do.
        #[command(subcommand)]
        action: ServerAction,
    },
    /// Create the fleet's private CA and per-node certificates.
    Tls {
        /// What to create.
        #[command(subcommand)]
        action: TlsAction,
    },
}

/// `fleetctl server` subcommands.
#[derive(Subcommand)]
pub enum ServerAction {
    /// Start a server in its own tmux session, model-<name>.
    Start {
        /// The server's name in the models configuration.
        name: String,
        /// Path to the node configuration.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
    },
    /// Stop a server: end its tmux session.
    Stop {
        /// The server's name in the models configuration.
        name: String,
        /// Path to the node configuration.
        #[arg(long, default_value = "config/node.toml")]
        config: PathBuf,
    },
}

/// `fleetctl tls` subcommands.
#[derive(Subcommand)]
pub enum TlsAction {
    /// Create the fleet CA (once, on one machine).
    Ca {
        /// Directory for fleet-ca.crt and fleet-ca.key.
        #[arg(long)]
        out: PathBuf,
    },
    /// Sign a server certificate for one node with the fleet CA.
    Cert {
        /// Directory holding fleet-ca.crt and fleet-ca.key.
        #[arg(long)]
        ca: PathBuf,
        /// Fleet name of the node; also the file name.
        #[arg(long)]
        name: String,
        /// A DNS name or IP address the node is reached by
        /// (repeatable). The node name and loopback are included.
        #[arg(long = "host", value_name = "HOST")]
        hosts: Vec<String>,
        /// Directory for <name>.crt and <name>.key.
        #[arg(long)]
        out: PathBuf,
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

/// Row orders of `fleetctl projects`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Sort {
    /// By checkout path.
    Path,
    /// Largest build output first.
    Build,
    /// Largest total size first.
    Total,
}

/// Cleanup levels of `fleetctl clean`, smallest loss first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CleanLevel {
    /// Only incremental/ in each profile.
    Incremental,
    /// Everything but the executables and libraries at the top of
    /// each profile; the next build starts from zero.
    KeepBinaries,
    /// Each profile directory whole (target/debug, ...).
    Profile,
    /// Each Cargo target directory whole.
    Target,
}

/// Parse arguments and run. Returns the process exit code.
pub fn run() -> i32 {
    match Cli::parse().command {
        Some(Command::Projects {
            config,
            format,
            git,
            sort,
        }) => crate::projects::run(&config, format, &git, sort),
        Some(Command::Clean {
            checkout,
            level,
            confirm,
            config,
            format,
        }) => {
            let level = match level {
                CleanLevel::Incremental => build_clean::Level::Incremental,
                CleanLevel::KeepBinaries => build_clean::Level::KeepBinaries,
                CleanLevel::Profile => build_clean::Level::Profile,
                CleanLevel::Target => build_clean::Level::Target,
            };
            crate::clean::run(&config, &checkout, level, confirm.as_deref(), format)
        }
        Some(Command::System { config, format, df }) => crate::system::run(&config, format, &df),
        Some(Command::Update { config, git }) => match catalog_types::config::load(&config) {
            Err(e) => {
                eprintln!("fleetctl: {e}");
                2
            }
            Ok(loaded) => match loaded.update {
                None => {
                    eprintln!(
                        "fleetctl: {} has no [update] section (repo, cargo, install)",
                        config.display()
                    );
                    2
                }
                Some(u) => {
                    let settings = self_update::types::Settings {
                        git,
                        cargo: u.cargo,
                        repo: u.repo,
                        install: u.install,
                    };
                    let report = self_update::job::update(&settings);
                    println!("{}", report.text());
                    report.exit_code()
                }
            },
        },
        Some(Command::Serve { config, git, df }) => {
            node_api::run(&config, node_api::state::Tools { git, df })
        }
        Some(Command::Tls {
            action: TlsAction::Ca { out },
        }) => fleet_tls::issue::run_ca(&out),
        Some(Command::Tls {
            action:
                TlsAction::Cert {
                    ca,
                    name,
                    hosts,
                    out,
                },
        }) => fleet_tls::issue::run_cert(&ca, &name, &hosts, &out),
        Some(Command::Sessions { config, format }) => {
            let name = format.to_possible_value().map(|v| v.get_name().to_string());
            session_catalog::command::run_sessions(&config, name.as_deref().unwrap_or("human"))
        }
        Some(Command::Declare {
            config,
            session,
            agent,
            model,
            provider,
            runs_on,
            note,
        }) => {
            let declaration = session_catalog::Declaration {
                cli: agent,
                model,
                provider,
                runs_on,
                note,
            };
            session_catalog::command::run_declare(&config, session.as_deref(), &declaration)
        }
        Some(Command::Models { config, format }) => match models_file(&config) {
            Ok(Some(file)) => model_inventory::command::run(&file, format_name(format)),
            Ok(None) => {
                let config = config.display();
                eprintln!(
                    "fleetctl: {config} has no [models] section; add [models] config = \"<models.toml>\" (see config/models.toml)"
                );
                2
            }
            Err(why) => {
                eprintln!("fleetctl: {why}");
                2
            }
        },
        Some(Command::Gpu { config, format }) => {
            let settings = models_file(&config).and_then(|file| match file {
                Some(file) => model_inventory::config::load(&file),
                None => Ok(model_inventory::ModelsConfig::default()),
            });
            match settings {
                Ok(settings) => {
                    gpu_facts::command::run(&settings.gpu.nvidia_smi, format_name(format))
                }
                Err(why) => {
                    eprintln!("fleetctl: {why}");
                    2
                }
            }
        }
        Some(Command::Status { config, format, df }) => status(&config, format, &df),
        Some(Command::Servers { config, format }) => match servers(&config) {
            Ok(servers) => model_serve::command::run_list(&servers, format_name(format)),
            Err(why) => {
                eprintln!("fleetctl: {why}");
                2
            }
        },
        Some(Command::Server { action }) => {
            let (name, config, start) = match action {
                ServerAction::Start { name, config } => (name, config, true),
                ServerAction::Stop { name, config } => (name, config, false),
            };
            match servers(&config) {
                Ok(servers) => model_serve::command::run_act(&servers, &name, start),
                Err(why) => {
                    eprintln!("fleetctl: {why}");
                    2
                }
            }
        }
        None => Cli::command().print_help().map_or(2, |()| 0),
    }
}

/// The models configuration file the node configuration names,
/// if it names one.
fn models_file(config: &std::path::Path) -> Result<Option<PathBuf>, String> {
    let node = catalog_types::config::load(config).map_err(|e| e.to_string())?;
    Ok(node.models.map(|models| models.config))
}

/// A format as the report commands of other crates take it.
fn format_name(format: Format) -> &'static str {
    match format {
        Format::Human => "human",
        Format::Toml => "toml",
        Format::Json => "json",
    }
}

/// `fleetctl status`: collect this node's facts and judge them.
fn status(config: &std::path::Path, format: Format, df: &std::path::Path) -> i32 {
    let judged = catalog_types::config::load(config)
        .map_err(|e| e.to_string())
        .and_then(|node| {
            let thresholds = node.status.as_ref().and_then(|s| s.thresholds.as_deref());
            let rules = node_status::rules::load(thresholds)?;
            let clock = chrono::Local::now();
            let now = clock.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            let facts = node_facts::collect(&node, df);
            let stored = node_status::status(&facts, None, &rules, &now);
            // As the node manager does: GPUs and model servers
            // as they are now, and the configured certificate.
            let servers = servers(config)?;
            let gpu = gpu_facts::collect(&servers.nvidia_smi);
            let list = model_serve::status::list(&servers).servers;
            let cert = node.serve.tls_cert.as_deref();
            let cert = cert.map(fleet_tls::server::not_after);
            let seen = host_status::Now {
                host: Some(&facts.host),
                gpu: Some(&gpu),
                servers: &list,
                cert_not_after: cert.as_ref(),
                now_unix: clock.timestamp(),
            };
            Ok(host_status::with(stored, &seen, &rules))
        });
    match judged {
        Ok(status) => node_status::report::run(&status, format_name(format)),
        Err(why) => {
            eprintln!("fleetctl: {why}");
            3
        }
    }
}

/// This node's model servers and the tmux server they run on,
/// from the node configuration and the models configuration it
/// names.
fn servers(config: &std::path::Path) -> Result<model_serve::Servers, String> {
    let node = catalog_types::config::load(config).map_err(|e| e.to_string())?;
    let models = node
        .models
        .map(|models| model_inventory::config::load(&models.config))
        .transpose()?;
    let tmux = model_serve::Tmux {
        program: node.terminal.tmux.unwrap_or_else(|| "tmux".into()),
        socket: node.terminal.tmux_socket,
    };
    Ok(model_serve::Servers::of(models.as_ref(), tmux))
}
