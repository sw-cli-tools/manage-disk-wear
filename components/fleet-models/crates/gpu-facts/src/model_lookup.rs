//! Screen-scrape the model a GPU process is serving. Driver
//! names for rewritten processes (vLLM's `VLLM::EngineCore`, set
//! via setproctitle) hide what is running, and vLLM closes its
//! weight files after loading them into GPU memory. The evidence
//! lives per pid in `/proc/<pid>`, in order of trust: an
//! `FLEET_MODEL` or `VLLM_MODEL` environment variable the serve
//! script exports, the command line of the launching parent (the
//! token after `serve`, or after `--model`), open weight files
//! under `/proc/<pid>/fd` (llama.cpp keeps its gguf mapped), and
//! last, the shared model log the serve scripts append to
//! (`~/.config/fleetctl/gpu-models.log`, last one wins). Read as
//! the same user -- no ps, no lsof, no shell.

use std::path::{Path, PathBuf};

use crate::types::GpuProcess;

/// What one pid offers the walk: a model from its environment or
/// command line, an open file that names a model, and its parent.
#[derive(Debug, Clone)]
pub struct Level {
    /// Model declared by an env var (`FLEET_MODEL`, `VLLM_MODEL`).
    pub env_model: Option<String>,
    /// Command line (argv, NULs turned to spaces).
    pub args: Option<String>,
    /// An open file that names a model.
    pub model_file: Option<String>,
    /// Parent pid, when there is one.
    pub ppid: Option<u32>,
}

/// Give every process a `model` when its own name suggests a
/// model server whose title was rewritten. The shared log is the
/// last resort: it is the model the serve scripts last started,
/// not necessarily this process.
pub fn enrich(processes: &mut [GpuProcess]) {
    for process in processes {
        if !process.name.to_lowercase().contains("vllm") {
            continue;
        }
        process.model = model_for_pid(process.pid, 3).or_else(shared_log_model);
    }
}

/// Walk up from `start_pid` through at most `hops` parents. The
/// first piece of evidence wins: an env model, a command-line
/// model, an open weights file. A level with no evidence just
/// climbs; a missing process ends the walk. `fetch` is the seam
/// tests use instead of /proc.
pub fn walk_model(
    start_pid: u32,
    hops: usize,
    fetch: &dyn Fn(u32) -> Option<Level>,
) -> Option<String> {
    let mut current = start_pid;
    for _ in 0..=hops {
        let level = fetch(current)?;
        if let Some(model) = level.env_model {
            return Some(model);
        }
        if let Some(model) = level.args.as_deref().and_then(GpuProcess::model_from_args) {
            return Some(model);
        }
        if let Some(model) = level
            .model_file
            .as_deref()
            .and_then(GpuProcess::model_from_path)
        {
            return Some(model);
        }
        current = level.ppid?;
    }
    None
}

/// The model a pid is serving, walked from /proc.
pub fn model_for_pid(start_pid: u32, hops: usize) -> Option<String> {
    walk_model(start_pid, hops, &|pid| {
        let base = PathBuf::from("/proc").join(pid.to_string());
        Some(level_of(&base))
    })
}

/// Everything /proc says about one pid.
fn level_of(base: &Path) -> Level {
    let read = |name: &str| std::fs::read_to_string(base.join(name)).ok();
    Level {
        env_model: read("environ").and_then(|text| {
            text.split('\0').find_map(|entry| {
                ["FLEET_MODEL=", "VLLM_MODEL="].iter().find_map(|name| {
                    entry
                        .strip_prefix(name)
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned)
                })
            })
        }),
        args: read("cmdline").map(|text| text.replace('\0', " ")),
        model_file: std::fs::read_dir(base.join("fd")).ok().and_then(|fds| {
            fds.flatten().find_map(|entry| {
                let target = std::fs::read_link(entry.path()).ok()?;
                GpuProcess::model_from_path(&target.to_string_lossy())
            })
        }),
        ppid: read("stat").and_then(|text| {
            let tail = text.rsplit_once(')')?.1;
            let mut fields = tail.split_whitespace();
            fields.next()?;
            fields.next()?.parse().ok()
        }),
    }
}

/// The model the serve scripts last started: they append one line
/// (the model id) to `~/.config/fleetctl/gpu-models.log` and the
/// last line wins -- one model sits on the node's GPU at a time.
/// A timestamped line is fine; the last field is taken.
pub fn shared_log_model() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    let path = Path::new(&home).join(".config/fleetctl/gpu-models.log");
    let text = std::fs::read_to_string(path).ok()?;
    text.lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.split_whitespace().last().unwrap_or(line).to_owned())
}
