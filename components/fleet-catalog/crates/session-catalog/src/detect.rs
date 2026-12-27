//! Detection: the agent CLI running in the foreground of a
//! terminal, and the model named on its command line. Only what
//! the process list shows; a model chosen in a CLI's own
//! configuration or inside the session is not seen here.

/// Agent CLIs recognized by their program name.
pub const KNOWN: [&str; 6] = [
    "claude",
    "codex",
    "antigravity",
    "opencode",
    "gemini",
    "aider",
];

/// Programs that run a script named by their next argument.
const RUNNERS: [&str; 6] = ["node", "bun", "deno", "python", "python3", "env"];

/// The agent CLI in the foreground of terminal `tty` and its
/// `--model`, from `ps -A -o tty=,stat=,args=` output. `tty` is
/// the device path (`/dev/pts/3`, `/dev/ttys003`).
pub fn detect(processes: &str, tty: &str) -> Option<(String, Option<String>)> {
    let short = tty.strip_prefix("/dev/").unwrap_or(tty);
    if short.is_empty() {
        return None;
    }
    processes.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let (on, stat) = (words.next()?, words.next()?);
        // "+" marks the terminal's foreground process group.
        if on != short || !stat.contains('+') {
            return None;
        }
        let args: Vec<&str> = words.collect();
        let at = cli_at(&args)?;
        Some((program(args[at]).to_string(), model(&args[at + 1..])))
    })
}

/// A program's name: the last path component, without a script
/// extension.
fn program(word: &str) -> &str {
    let name = word.rsplit('/').next().unwrap_or(word);
    [".js", ".mjs", ".py"]
        .iter()
        .find_map(|ext| name.strip_suffix(ext))
        .unwrap_or(name)
}

/// Index of the argument that names a known agent CLI: the
/// program itself, or the script a runner was given.
fn cli_at(args: &[&str]) -> Option<usize> {
    let first = program(args.first()?);
    if KNOWN.contains(&first) {
        return Some(0);
    }
    let script = args.get(1).map(|word| program(word))?;
    (RUNNERS.contains(&first) && KNOWN.contains(&script)).then_some(1)
}

/// The model named by `--model X`, `--model=X` or `-m X`.
fn model(args: &[&str]) -> Option<String> {
    args.iter().enumerate().find_map(|(i, arg)| {
        let value = match arg.strip_prefix("--model=") {
            Some(value) => Some(value),
            None if *arg == "--model" || *arg == "-m" => args.get(i + 1).copied(),
            None => None,
        };
        value
            .filter(|v| !v.is_empty() && !v.starts_with('-'))
            .map(String::from)
    })
}
