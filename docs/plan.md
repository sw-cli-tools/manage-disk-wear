# manage-disk-wear -- Implementation Plan

Development is driven by agentrail sagas (one active saga in
`.agentrail/`, finished sagas archived to `.agentrail-archive/`).
This roadmap comes out of `docs/research.pdf`, the design conversation
behind this repository. The Linux parts come first: the Arch nodes
hold the replaceable drives, the always-on Arch workstation is the
primary controller, and every macOS capability (RAM disks, native
Apple builds) depends on the Linux snapshot store and sync targets
existing first.

## What this system does

A fleet of machines runs AI coding agents, Rust builds, and local
model servers. The expensive-to-replace internal SSDs (soldered NAND
on the MacBook Pro, proprietary modules on the Mac Studio) must see
as little write churn as possible; the Arch Linux boxes have
abundant RAM and removable, swappable SSDs and HDs that are cheap to
replace. This repository provides the Rust tools that:

1. Measure drive wear everywhere: parse `smartctl -j` telemetry
   (NVMe: percentage used, available spare vs threshold, media and
   data integrity errors, data units written; ATA: overall health,
   error log, reallocated/pending/uncorrectable sectors), append
   timestamped TOML snapshots keyed by host and drive serial, and
   compute wear velocity and projected threshold dates.
2. Keep high-churn I/O off the Macs: cargo target trees, agent
   logs, scratch workspaces, and downloads land on Arch drives (or
   RAM disks on the Macs, flushed to Arch archives over rsync).
3. Run allow-listed build/test/cleanup jobs on Arch workers, driven
   by REST and MCP endpoints over the 2.5GbE LAN or SSH tunnels.
4. Show one dashboard of wear and workload placement across all
   connected systems, including ones currently powered down
   (last-seen snapshots, offline badges).

Fleet facts the design assumes:

- `super`: 24x7 Mac Studio M1 Ultra, 64 GB unified memory. Shadow
  monitor/dashboard and native Apple Silicon builds. Keep heavy
  churn off its internal SSD.
- `large12`: 24x7 Arch Linux workstation (Lenovo, 256 GB RAM,
  RTX 5060 GPU, large HD for archives). Primary controller, web
  dashboard, Linux build farm.
- A MacBook Pro M1 Max and many Arch servers with removable
  HDs/SSDs; USB-C/Thunderbolt enclosures (some need `-d sat` and
  friends to pass S.M.A.R.T. through); 2.5GbE LAN; intermittent
  node power is normal, not an error.

## Non-negotiable conventions

From the research conversation; every step obeys these.

- Rust only for CLIs and daemons: no Python, no bash/zsh glue.
  External tools (`smartctl`, `rsync`, `diskutil`, `hdiutil`,
  `cargo`) are spawned with `std::process::Command` and explicit
  argument arrays, never `sh -c` strings.
- TOML over JSON everywhere state lives (config, snapshots,
  histories, job manifests, reports). JSON only at wire contracts
  that require it: `smartctl -j` output, MCP/HTTP payloads.
  One exception, at the user's request: the hub's history of
  indicators (HIS-1) is a SQLite file, kept to a few KB a day.
- Component layout: `components/<name>/` is its own Cargo
  workspace of small crates. There is no root workspace (Cargo
  forbids nesting); cargo commands run inside a component
  directory, and `.cargo/config.toml` points every build at the
  repository-root `./target`. Caps: at most 5 crates per
  component, 5 modules per crate, 5 functions per module.
  `main.rs` and `lib.rs` contain zero functions: only `mod`/
  `pub mod` and `pub use` declarations, with a single call into a
  submodule entry function in `main.rs`.
- Per-drive `smartctl` arguments (including USB bridge `-d` hints:
  `sat`, `sntasmedia`, `sntjmicron`, `sntrealtek`) are configurable
  per device ID in TOML; unsupported attributes are reported, not
  guessed.
- Offline nodes are normal: collection and sync treat SSH timeouts
  and powered-off hosts as non-fatal skips and record `last_seen`.
- Never overwrite a running binary in place: stage into a versioned
  directory and atomically swap a symlink.
- RAM disks are volatile: everything irreplaceable is flushed to a
  real drive before detach; full backups before any heavy
  self-test or drive swap.
- Tests use committed fixture outputs (real `smartctl -j` samples
  for NVMe, ATA, and bridge devices); no test talks to hardware.
  No panics on any input: bad telemetry is a reported error value.
- ASCII-only markdown docs, American spellings, `sw-checklist` and
  `sw-markdown-checker` clean. Minimal checks before a commit
  (fmt, clippy `-D warnings`, tests of touched crates); the fuller
  gate at step close.

## Repository layout (target)

```
manage-disk-wear/
|-- .cargo/config.toml          # shared build config: one ./target
|-- CLAUDE.md / AGENTS.md       # agentrail briefing + repo policy
|-- LICENSE, COPYRIGHT          # MIT, (c) 2026 Michael A Wright
|-- docs/                       # plan.md, research.pdf
|-- config/
|   |-- fleet.toml              # hosts, roles (mac/arch/cloud), SSH targets
|   `-- thresholds.toml         # wear alerts, retire %, RAM disk caps, prune rules
|-- components/
|   |-- wear-telemetry/         # Saga 1 (5 crates): SMART ingestion, TOML
|   |                          #   history, wear forecasting, wearctl CLI,
|   |                          #   drive labels
|   |-- arch-workers/           # Saga 2 (4 crates): scoped build/test/log
|   |                          #   worker (REST + MCP) for Arch nodes
|   |-- wear-dashboard/         # Saga 3 (4 crates): fleet dashboard,
|   |                          #   primary on large12
|   `-- mac-offload/            # Saga 4 (3 crates): macOS RAM disks and
|                              #   rsync flushes to Arch archives
`-- snapshots/                  # runtime state (gitignored): per-host,
                               #   per-drive TOML snapshots
```

There is no root workspace: Cargo forbids nesting one workspace
inside another, so `components/<name>/` is itself the workspace.
Cargo commands run inside a component directory, and
`.cargo/config.toml` points every build at the repository-root
`./target` so all components share one build cache.

## Saga 1 -- linux-telemetry  [ACTIVE]

Goal: on an Arch Linux node, `wearctl snapshot` walks every
configured drive, runs `smartctl -x -j` (with per-device bridge
hints where needed), normalizes NVMe and ATA wear fields, appends a
TOML snapshot per drive serial, and `wearctl forecast` prints wear
velocity and projected threshold dates from at least two samples.
A systemd service + timer runs collection on a schedule and
tolerates missing drives and dead nodes without failing.

| #  | Step slug          | Delivers |
| -- | ------------------ | -------- |
| 1  | telemetry-scaffold | `components/wear-telemetry` workspace with `smart-probe`, `wear-store`, `wear-forecast`, `wearctl` stubs; `config/fleet.toml` and `config/thresholds.toml` schemas plus loaders; zero-function mains; `cargo check --workspace` zero warnings; `wearctl --version` |
| 2  | smart-probe        | run `smartctl -x -j` per configured device (per-device args from TOML, bridge `-d` hints), parse NVMe (`percentage_used`, `available_spare`, `available_spare_threshold`, `media_errors`, `data_units_written`) and ATA attributes/health into one normalized report; committed fixtures for NVMe, SATA SSD, spinning HD, and a bridge device; unsupported fields flagged, never guessed |
| 3  | wear-store         | snapshot files at `snapshots/<host>-<serial>.toml` (`collected_at`, host, device, model, serial, wear fields), append-only history, a compact TOML index, prune by age and count from `thresholds.toml`; single-writer file locking |
| 4  | wear-forecast      | wear velocity (`pct/day`, `TB/day`) from two or more samples, projected dates for configurable thresholds (50/80/100%), an explicit insufficient-history result below two samples; unit and property tests on the math |
| 5  | wearctl-cli        | clap CLI: `snapshot`, `forecast`, `status`, `prune` subcommands; human and TOML output modes; exit codes and error text pinned by tests |
| 6  | arch-collector     | systemd service + timer units invoking collection on an Arch node; multi-device scans skip missing drives non-fatally; logs land in a rotated directory; collection after a reboot appends new entries correctly |

## Saga 2 -- arch-workers  [PLANNED]

Goal: an Arch node with removable storage serves a scoped build/test
worker: agents trigger allow-listed cargo jobs and cleanup tasks
over REST/MCP; all writes stay on the target removable mount; the
daemon runs under systemd.

Planned steps: `job-runner` (TOML job specs, allow-list of commands
and workspace roots, `CARGO_TARGET_DIR` on the removable drive,
scratch cleanup), `worker-http` (axum REST: trigger job, poll
status, disk and wear summary; token auth; bind to the private
interface only), `arch-workerd` (daemon binary: config load,
lifecycle, logging, systemd unit), `worker-mcp` (MCP tools: run
scoped build, fetch log tail, clean scratch, report status).

## Saga 3 -- wear-dashboard  [PLANNED]

Goal: `large12` serves the primary fleet dashboard: every host and
drive with current wear, daily/weekly rates, projected replacement
dates, and online/offline badges (last-seen age), plus scoped
control actions (trigger a probe, update thresholds, request a
sync). State stays TOML on `large12`; powered-down nodes show their
last snapshot, never a gap.

Planned steps: `dash-store` (central store, pull snapshots from
nodes over SSH/rsync, online/offline/last-seen tracking),
`dash-api` (REST for fleet wear, forecasts, offline status, scoped
control), `dash-ui` + `wear-dashd` (embedded HTML dashboard and
daemon, systemd service, LAN/Tailscale binding, token for control
endpoints).

## Saga 4 -- mac-offload  [PLANNED]

Goal: on the Macs, builds run inside an APFS RAM disk
(`CARGO_TARGET_DIR` in the mount), finished binaries are copied out
to staging and flushed to an Arch HD over rsync, and the RAM disk
is detached to give memory back to local LLMs. macOS tools only;
the Arch side already exists from Sagas 1-3.

Planned steps: `ramdisk-ctl` (free-memory check, create/mount/
detach RAM disks via `diskutil`/`hdiutil`, conservative sizing),
`ssh-sync` (rsync over SSH with dry-run, TOML sync profiles, no
macOS-only flags like `-E`), `offload-cli` (combined CLI: ramdisk
lifecycle, flush, prune; the sequential build-and-copy loop for
per-component target directories).

## Saga 5 -- shadow-and-farm  [PLANNED]

Goal: resilience and distribution. `super` mirrors the fleet TOML
state and serves the shadow dashboard; a build farm on `large12`
builds Linux targets (and cross targets where clean) while `super`
natively builds Apple targets; artifacts are staged under
`artifacts/<repo>/<commit>/<target>/<binary>` and installed by
atomic symlink swap.

Planned steps: `shadow-sync` (primary-to-shadow TOML replication
with `updated_at`/lease rule against split brain), `dashd-shadow`
(wear-dashd on `super`, launchd), `build-farm` (change notification,
isolated checkouts, per-target directories on replaceable drives),
`artifact-delivery` (staging layout, `current` symlink, never
overwrite a running binary).

## Sagas 6-8 -- fleet console  [SAGA 6 DONE, 7 IN PROGRESS]

Goal: a web front-end for managing projects across every Mac,
Arch Linux, and cloud system: a node manager per system serving
tmux-backed PTYs to browser terminals, a catalog of which agent
CLI and model works on which agentrail saga/step per project,
per-system wear and file system views, local model and GPU views,
a searchable project table with disk usage, and build-directory
cleanup that can keep binaries. `docs/features.md` is the feature
list, design rationale, and non-functional requirements; feature
ids below refer to it.

These sagas overlap Sagas 2 and 3. Decided 2026-12-26
(`docs/features.md` D-1, D-2): Saga 3 is folded into the console,
Saga 2's job runner is served by the node manager, and Saga 6
runs beside Saga 1. Because `.agentrail/` holds one active saga,
Saga 6 steps are recorded in the linux-telemetry saga with a
`fleet` slug prefix and closed out of order (`agentrail close`),
leaving the Saga 1 cursor where it is.

| Saga | Component(s)                    | Planned steps |
| ---- | ------------------------------- | ------------- |
| 6 fleet-node    | `fleet-catalog`, `fleet-node`   | `catalog-types` (shared TOML/JSON types), `project-scan` (repositories under configured roots, git state, on-disk usage, build dirs: CAT-1, PRJ-5, CLN-1), `saga-read` (read-only `.agentrail/` status: CAT-2), `node-facts` (file systems, wear from the snapshot store: SYS-1..4), `fleetctl` (one binary: `fleetctl projects` and friends, then `fleetctl serve` as the node manager with a read-only JSON API, systemd and launchd units: ARC-1, ARC-4) |
| 7 fleet-console | `fleet-node`, `fleet-console`   | `hub-store` (pull, cache, last-seen: ARC-2, ARC-3), `console-ui` Systems and Projects views (SYS, PRJ-1..4), `pty-serve` + terminal page (tmux attach over WebSocket, one terminal at a time: PTY-1..4, PTY-6), `agent-detect` + session catalog (CAT-3..5), `build-clean` (levels, dry run, audit log: CLN-2..4) |
| 8 fleet-models  | `fleet-models`, `fleet-console` | `model-inventory` (LLM-1, LLM-2), `model-serve` (TOML server definitions, start/stop/status: LLM-3..5), `gpu-facts` (nvidia-smi and Apple silicon sources: GPU-1..3), session launch with declared CLI and model (PTY-5, CAT-6) |

Saga 6 as built (saga steps 015-019): `components/fleet-catalog`
(`catalog-types`, `project-scan`, `saga-read`) and
`components/fleet-node` (`node-facts`, `node-api`, `fleetctl`).
`fleetctl projects`, `fleetctl system`, and `fleetctl serve`
(`GET /v1/`, `/v1/health`, `/v1/projects`, `/v1/system`) work on
Linux. Carried into Saga 7:

- Run and fix on macOS; replace the hand-written macOS fixtures
  in `components/fleet-node/crates/node-facts/fixtures/` with
  real captures from max or super.
- Build output redirected outside the checkout (PRJ-6), drive
  size and replaceability (SYS-2), partition-to-drive mapping
  (SYS-3), and space by category (SYS-4).
- `wearctl snapshot` (Saga 1) must exist before `fleetctl system`
  has stored wear to show; until then the drive list is empty.

Build cleanup was pulled ahead of the web UI (saga step 021)
after the first scan of max showed 372 GiB of build output on a
94%-full soldered SSD: `fleetctl clean <checkout> --level
incremental|keep-binaries|profile|target` (CLN-1..4, crate
`build-clean` in `components/fleet-node`), a dry run unless
`--confirm <checkout name>` is given, and `fleetctl projects
--sort build` with a totals line. Cargo has two profile layouts
(older: `deps/` and `.fingerprint/`; newer: everything under
`build/<package>/<hash>/`, plus two more lock files); the scanner
and the cleaner handle both, pinned by tests that run real
`cargo`. Saga 7 keeps the cleanup UI (dry-run list and confirm in
the browser) and bulk cleanup (CLN-5).

### Saga 7 so far (steps 022, 023)

Any node manager becomes a hub by setting `[hub] enabled = true`
and listing the fleet's node managers under `[[hub.nodes]]` in
its `config/node.toml`. New component `components/fleet-console`:

| Crate | Role |
| --- | --- |
| `hub-store` | Pull `/v1/projects` and `/v1/system` from every node, keep the last answer per node, cache it as TOML |
| `hub-api` | `GET /api/fleet` (behind the token) and the UI file routes |
| `console-ui` | The web UI: HTML, CSS, JavaScript compiled into the binary |

The UI has two views. Projects: every checkout in the fleet,
with search, sort on any column, and filters (node, uncommitted
changes, build output, saga); the view state is in the URL.
Systems: one card per node with host facts, file systems, and
stored drive wear. A node that does not answer is shown offline
with its last data and the time it was last seen, also after a
hub restart. The hub rewrites a node's cache file at most once
per `cache_write_secs` (default 15 minutes).

Checked in a real browser against three local node managers.

### Saga 7 terminals (steps 024, 025)

A node manager with `[terminal] enabled = true` serves
`/v1/terminal` (a WebSocket carrying a PTY) and `/v1/sessions`.
The PTY runs `tmux new-session -A -s <name> -c <checkout>`, so a
session outlives the browser tab, the hub, and the node manager;
without tmux it runs a login shell and says the session is not
persistent. New crate `pty-serve` in `components/fleet-node`.
The hub relays `/api/terminal?node=...` to the node with that
node's token; the browser sends the hub's token in its first
WebSocket message, because a browser cannot set a header on a
WebSocket. The Terminal view shows one terminal at a time with a
switcher over every tmux session and checkout in the fleet
(`Alt+Shift+Up/Down` steps through them); every Projects row
links to a terminal in that checkout. The terminal emulator is
xterm.js 6.0.0, vendored under
`components/fleet-console/crates/console-ui/assets/vendor/`.

Access rules: terminals are off by default; they need the bearer
token like every other route; a terminal starts only in a
checkout the scan reports or in the home directory; a WebSocket
upgrade whose `Origin` is not the serving host is refused, so a
web page from elsewhere cannot reach a terminal on a loopback
server. A terminal is still a shell as the user running
`fleetctl serve`, for anyone holding the token, and traffic is
not encrypted: keystrokes and the token cross the LAN in clear
text. Do not enable terminals on a network you do not trust
until TLS is added.

Checked in a real browser: tmux session through the hub, resize,
switcher, re-attach after leaving the view, plain shell on a
node without tmux, and the message for a node with terminals
disabled. Not checked: macOS, Safari, Firefox.

Known gaps: two checkouts with the same directory name on one
node share a default session name; read-only attach (PTY-7) is
not built; in the headless test browser the last terminal column
was clipped by a pixel or two.

### Saga 7 TLS (step 026)

`[serve] tls_cert` and `tls_key` make a node manager serve HTTPS
(and WSS for terminals). A hub reaches `https://` nodes trusting
`[hub] ca_file` (a node entry may name its own `ca_file`). The
trust anchor is a private fleet CA: `fleetctl tls ca` creates it
once, `fleetctl tls cert` signs one certificate per node (valid
for the node name, each `--host`, and loopback; 820 days). Keys
are written owner-only and never overwritten. New crate
`fleet-tls` in `components/fleet-console` (server, client,
listener, issue); the crypto backend is aws-lc-rs through rustls,
which needs a C compiler at build time. Without TLS, a node
manager that serves terminals beyond loopback prints a warning
at start; it is not refused.

Checked with the real binaries: `curl --cacert` accepts the
chain, `curl` without the CA refuses it, and a terminal opened in
a browser runs over WSS through an HTTPS hub to an HTTPS node.
The test browser ignored certificate errors (it cannot import a
CA), so browser trust after importing the CA is not checked.
There is no certificate renewal or revocation, and the hub does
not present a client certificate: access control is still the
bearer token.

`docs/fleet-setup.md` is the step-by-step setup and manual test.

### Saga 7 session catalog (step 038)

Which agent CLI and model work in which tmux session (CAT-3,
CAT-4, CAT-7). New crate `session-catalog` in
`components/fleet-catalog` (list, detect, declare, command); the
session types moved to `catalog-types`, and `pty-serve` lost its
`sessions` module and gained `annotate`.

- Detected: the agent CLI in the foreground process group of the
  session's active pane and its `--model`/`--model=`/`-m` flag,
  from one `ps -A -o tty=,stat=,args=` call. Nothing else is
  read: a model set inside a CLI or in its configuration file is
  "unknown", not guessed (the per-CLI configuration adapters of
  CAT-4 are not built).
- Declared: five tmux session options (`@fleet_cli`,
  `@fleet_model`, `@fleet_provider`, `@fleet_runs_on`,
  `@fleet_note`), so a declaration lives and ends with its
  session and the node manager still keeps no state. Set with
  `fleetctl declare` (the current tmux session by default) or
  from the Terminal view. Declared wins field by field; a
  detected model is dropped when the declared CLI is a different
  one.
- `GET /v1/sessions` is now served whether or not terminals are
  enabled (it is read-only) and says which in `terminals`.
  `POST /v1/sessions/{name}/agent` is the node manager's first
  write route; it needs `[terminal] enabled = true`, so a node
  without terminals stays read-only. The hub proxies it at
  `POST /api/sessions/{node}/{session}/agent`.
- The hub pulls sessions with projects and system facts
  (`NodeView.sessions`); a node manager too old to serve them is
  still online. The Projects view shows them in an
  "Agent / model" column, searchable and filterable.

Checked with real binaries and a browser on Linux: detection of
a stand-in agent process, `fleetctl declare` from inside tmux,
the column across two nodes, the declare dialog and its refusal
text. Not checked: real agent CLIs (their process names and
flags are from their documentation, not observed here), macOS
`ps` output (the fixture is hand-written), tmux older than 3.4.

Known gaps: sessions outside tmux are not cataloged; provider
and where the model runs are only ever declared (the model
endpoint list, CAT-6, is Saga 8); a session is matched to a
checkout by its active pane's directory only; no history
(CAT-9).

### Saga 7 cleanup in the console (step 043)

A "Clean" action on every Projects row with build output opens a
dialog: the four levels of `fleetctl clean`, the dry-run list
with sizes for the chosen level, and a field for the checkout's
directory name; Delete is enabled only when the name matches,
the plan is not blocked by a running build, and the node allows
deletion (CLN-2..4).

- Node: `POST /v1/clean/plan` (dry run, always served) and
  `POST /v1/clean` (deletes) in `build-clean::http`; `audit.rs`
  was folded into `apply.rs` to stay within the module cap. Both
  only accept a checkout the latest scan reports. Deleting also
  needs `[clean] remote = true` (off by default), `confirm`
  equal to the directory name, and no build holding the Cargo
  lock; the plan is recomputed on the node at deletion time, so
  what the browser showed is never trusted. Every removed path
  goes to the node's deletion log, as with the CLI.
- After a deletion the node's background scan is woken, so sizes
  are current without waiting for `refresh_secs`.
- Hub: `POST /api/clean/{node}/plan` and `POST /api/clean/{node}`
  pass the request on with the node's token.
- `GET /v1/` now lists the write routes that are enabled and
  reports `read_only` accordingly.

Checked with real binaries, a real `cargo build` tree and a
browser on Linux: the dry run per level, the disabled state on a
node without `remote = true`, a wrong name, deletion at
keep-binaries (the binary still runs), the log entry, and the
sizes updating. Not checked: macOS; large trees (the hub waits
up to ten minutes for a deletion); a build starting between
plan and deletion other than through the lock test.

Not built: bulk cleanup (CLN-5), rebuild-cost hints naming a
cheaper node (CLN-6), non-Cargo trees (CLN-7), staging binaries
out (CLN-8). The deletion log is not shown in the console.

Saga 7 as scheduled is complete.

### Saga 8 model inventory and GPU telemetry (step 044)

A fourth component, `components/fleet-models`, with three
crates:

- `model-inventory`: the models configuration (`config/models.toml`
  is the example; a node names its own with `[models] config`),
  and a read-only scan of its roots. Recognized: GGUF,
  safetensors, ONNX, PyTorch (`.pt`, `.pth`) and whisper.cpp
  `ggml-*.bin` files; a model directory (`config.json` beside
  weights, or a `model_index.json` pipeline) as one entry; a
  Hugging Face hub cache entry (`models--org--name`) as one
  entry. Each has path, bytes, file count, newest modified
  date, and format (LLM-1). The kind (coding-llm, chat-llm, tts,
  text-to-image, text-to-video, speech-to-text, embedding) is
  only what the configuration declares per root or by a path
  rule; everything else is `unknown` (LLM-2).
- `gpu-facts`: `nvidia-smi` in query mode, parsed into per-GPU
  load, memory, temperature, power and per-process memory; a
  value the driver marks not available is listed as unsupported
  (GPU-1). A node without `nvidia-smi` says why it has no
  telemetry.
- `models-api`: `GET /v1/models` (the node keeps a scan for five
  minutes; `?refresh=1` scans now) and `GET /v1/gpu`.

`fleetctl models` and `fleetctl gpu` print the same on the
command line. The hub passes `GET /api/models/{node}` and
`GET /api/gpu/{node}` to the node, and the console has a Models
view: GPU cards per node, refreshed every five seconds while the
view is shown, and one searchable, sortable table of every
node's models with node and kind filters.

Checked with real binaries and a browser on Linux, three local
nodes, model files made for the test, and a stand-in
`nvidia-smi` that prints the fixture. Not checked: a real
`nvidia-smi` (the fixtures are hand-written from its
documentation), real model libraries, macOS. Known gaps: Ollama's
blob store is not recognized; a bare `.bin` is not counted as a
model; a model split over several GGUF files is one entry per
file.

### Saga 8 model servers (step 049)

`[[servers]]` in the models configuration defines what a node
can run: name, program, argument array, optional start
directory and environment, the model it serves, port, health
URL, expected memory (LLM-3). A fourth crate in `fleet-models`,
`model-serve`:

- Each server runs in its own tmux session, `model-<name>`, on
  the tmux server the node's terminals use. tmux is given the
  program and arguments as an array (no shell), and the pane is
  kept when the program ends, so a failed start can be read in
  its console. The server outlives the node manager, and "is it
  running" is asked of tmux; there is no pid file (LLM-4).
- State (LLM-5): `stopped` (no session); `failing` (its program
  ended, or its check still fails after `start_secs`);
  `starting` (check fails within `start_secs`); `healthy` (its
  `health_url` answers 2xx, or, without one, its port accepts a
  connection); `running` (alive with nothing to check it by:
  not called healthy). Also pid, uptime, resident memory from
  `ps`, and GPU memory when `nvidia-smi` lists the pid.
- `GET /v1/servers` is always served. `POST
  /v1/servers/{name}/start|stop` needs `[control] remote = true`
  in the models configuration (off by default) and is listed in
  `GET /v1/` when on. `fleetctl servers` and `fleetctl server
  start|stop <name>` do the same on the node.
- Hub: `GET /api/servers/{node}`, `POST
  /api/servers/{node}/{server}/start|stop`. Console: a "Model
  servers" table in the Models view with state, port, pid,
  uptime, memory, a Console link to the server's tmux session,
  Start / Stop / Restart where the node allows it, and "Used
  by": the catalog sessions whose model is the server's name
  (and that do not name another node as where it runs).

Checked with real binaries, real tmux and a browser on Linux,
with a small HTTP server standing in for a model server: start,
healthy, stop, a program that does not exist (failing, readable
in its console, cleared), refusal on a node without `remote`,
"Used by" from a declared session. Not checked: a real model
server (llama-server, mlx_lm.server, others), GPU memory per
server (no GPU here), macOS, tmux older than 3.4 (`new-session
-e` needs 3.2).

Limits: memory is the server's own process, not its children;
"Used by" matches on the declared model name only; stopping
ends the tmux session, which sends the program a hangup, with
no grace period of its own; no guard against starting more than
GPU memory allows (LLM-6).

### Saga 8 session launch (step 050)

`[[agents]]` and `[[endpoints]]` in the models configuration
name the agent CLIs a node can launch (program and argument
array) and the models they can be pointed at: model name,
provider, where it runs (`cloud` or a node), URL, which agents
may use it, environment (CAT-6). `{model}` and `{url}` in an
agent's arguments and environment are filled from the chosen
endpoint.

- `model-serve::launch`: `GET /v1/agents` lists the choices
  (environment values are not served). `POST
  /v1/sessions/launch` with `{path, agent, endpoint?}` starts
  the agent in that checkout, in a new tmux session
  `<directory>-<agent>`, and stores CLI, model, provider and
  where the model runs as the session's declaration, so the
  catalog shows them as declared from the first poll (PTY-5).
- Refused: launching on a node without `[terminal] enabled`
  (403); a path the scan does not report, an unknown agent or
  endpoint (404); an endpoint not meant for the agent, or an
  agent that needs a model or URL the choice does not give
  (400); a session of that name already existing (409). An
  agent that ends within 0.4 s (not installed, bad argument) is
  reported with its exit status and leaves no session.
- Hub: `GET /api/agents/{node}`, `POST /api/launch/{node}`.
  Console: "Launch" beside "Terminal" on each Projects row opens
  a dialog (agent, model, the command that will run, what will
  be declared) and then the new session's terminal.

Checked with real binaries, real tmux and a browser on Linux,
with a small program standing in for an agent CLI: the dialog on
a node with and without terminals, a launch landing in the
terminal with the right arguments, directory and environment,
the declared agent showing in the Projects view and under the
model server's "Used by", a second launch refused, a missing
program reported. Not checked: any real agent CLI (claude,
codex, antigravity, opencode), macOS.

Limits: one session per checkout and agent; the agent runs
without a shell, so its PATH and environment are those of the
node's tmux server, not of a login shell; the session ends when
the agent exits; there is no command-line `fleetctl launch`.

Next in Saga 8: Apple silicon GPU telemetry (GPU-2, open
decision D-4) and the "open monitor" terminal (GPU-3).

### Saga 9 status indicators [PLANNED]

Requested: colored indicators (green, yellow, red, and gray for
"not measured") for drive wear used, wear rate per month, and
free space on every file system, with thresholds; an overview
of the whole fleet on one page and a status tab per system.
`docs/features.md` section 4.8 holds the requirements (STA-1 to
STA-25), the proposed default thresholds, and further suggested
indicators. Three steps, in order:

1. `fleet-status-rules` [DONE, step 051]: the thresholds file,
   the levels, wear rate and time left from the snapshot
   history, file system space, `GET /v1/status`, `fleetctl
   status` (STA-1..5, STA-8, STA-12, STA-13). Node reachability
   (STA-11) moved to step 2: only a hub can judge it.
2. `fleet-status-overview` [DONE, step 052]: the fleet overview
   page (STA-6, STA-9, STA-11, STA-14).
3. `fleet-status-system-tab` [DONE, step 053]: the per-system
   status tab (STA-7) and the P2 indicators STA-16, STA-18..21,
   STA-23.

#### Saga 9 step 1 as built (step 051)

- `wear-forecast::velocity` (wear-telemetry): wear points and
  terabytes written per day over a window of a drive's stored
  samples, with the reason when there is no rate (fewer than two
  readings a day apart in the window).
- `node-facts`: each drive's row gains `wear_pct_per_month`,
  `written_tb_per_month`, `rate_days`, `rate_basis`,
  `rate_unknown` and `media_errors`. `[wear] rate_window_days`
  (default 30) in the node configuration sets the window.
- `node-status` (new crate in fleet-catalog): `rules` (built-in
  defaults, the node's thresholds file, `[[drive]]` and
  `[[filesystem]]` overrides), `judge`, `drives`, `space`,
  `report`. `config/status.toml` documents the file and equals
  the defaults (a test holds them equal).
- Node: `[status] thresholds = "..."`, `GET /v1/status`. A
  thresholds file that does not load stops `fleetctl serve`.
- `fleetctl status`: text with a word per level; exit 0, 1
  (yellow), 2 (red), 3 (configuration or thresholds).

Checked on Linux with real binaries and hand-written snapshot
files for four made-up drives (steady, write-heavy, worn with
media errors and an old reading, new with one reading): levels,
texts, overrides, a misspelled key refused with its line.
Not checked: any real drive's history (the fleet has at most a
few days of snapshots), macOS, SATA drives beyond the health
verdict (they report no wear percentage here, so their wear
indicators are gray).

`config/thresholds.toml` (wearctl's alert and retention rules,
Saga 1) stays as it is; its `warn_pct` and `urgent_pct` equal the
`wear_used` defaults here. Folding the two files into one is
left for when `wearctl status` is built.

Open for the user: the default thresholds are proposals; and
whether the Macs' internal drives get stricter `[[drive]]`
overrides.

4. `fleet-status-drive-kinds` [DONE, step 054] (requested while
   step 2 was being built): drive age against service
   life from a recorded manufacture date, red when past it even
   without errors (STA-26); the indicator set chosen by drive
   kind and by the metrics a drive reports (STA-27); unusual
   readings shown yellow as "unexpected" (STA-28).

#### Saga 9 step 2 as built (step 052)

- Node: `GET /v1/status` now also judges build output per file
  system (`build-output`: the share of a file system's used
  space that is build output of the scanned checkouts; limits
  `yellow_build_pct`, `red_build_pct` in `[space.root]` and
  `[space.other]`), and every yellow or red indicator carries
  `advice`: what to do about it.
- Hub: pulls `/v1/status` with the rest and caches it.
  `GET /api/status` gives the fleet: each node's indicators,
  whether the hub reaches it (`[reachability]` in the hub's
  thresholds: yellow from 10 minutes offline, red from a day;
  nodes in `expected_offline` are gray while away; a node never
  seen is yellow), nodes worst first, and counts. An offline
  node keeps its last indicators for showing; only its
  reachability is counted.
- Console: the Status view, first in the navigation. A fleet
  line with the counts; a card per node, worst first; groups
  Action needed, Attention, Unknown, OK (the first two open);
  each yellow or red line with its advice and a link to where
  to act (Projects filtered to that node and sorted by build
  output, or the Systems view). Level is a shape and a word as
  well as a color; values stay in the text color.

Checked with real binaries and headless Chromium on Linux: a hub
with four configured nodes (one with worn made-up drives and a
real cargo build tree, one healthy, one stopped after its first
pull, one never started), at desktop width in light and dark and
at phone width: order, counts, advice and links, groups staying
open across refreshes, the offline node's last levels set apart,
no sideways overflow, no page errors.
Not checked: macOS, Safari or Firefox, a real fleet.

Limits: `fleetctl status` does not scan projects, so it has no
build-output line (the node manager's answer has). The
"or enough to turn the space indicator green" part of STA-14 is
not built: build output is judged by its share alone. There is
no per-indicator history yet (STA-10).

#### `wearctl snapshot` (step 055)

Found when starting the drive-kinds step, and reported by max as
ISSUE-12: nothing wrote the snapshot store, so every wear
indicator was unknown on a real machine. `wearctl snapshot
--config <fleet layout> --store <dir>` now probes each
configured drive and appends one reading to
`<store>/<host>-<serial>.toml`. A reading carries the drive kind
(`nvme-ssd`, `sata-ssd`, `hard-disk`, from protocol and rotation
rate), power-on hours, and the `manufactured` date configured
for the device in the fleet layout (validated; never guessed). A
drive that cannot be read is skipped, unless it has a
manufacture date: then it is stored without S.M.A.R.T. fields so
its age can be judged. Step 012 keeps `forecast`, `status` and
`prune`. Tested with a stub smartctl replaying the committed
fixtures; not run against a real drive (none here). No timer is
installed: step 013.

#### Saga 9 drive kinds as built (step 054)

- A drive's indicators follow what it is (`kind` in its stored
  reading, from `wearctl snapshot`) and what it reports:

  | Kind | Indicators |
  | --- | --- |
  | `nvme-ssd` | wear used, wear rate, time left, spare blocks, drive health (media errors), drive age, reading age |
  | `sata-ssd` | wear used (gray: vendor attributes not read yet), drive health (verdict, error log), bad sectors, drive age, reading age |
  | `hard-disk` | drive health (verdict, error log), bad sectors, power-on hours, drive age, reading age |
  | no S.M.A.R.T. reading | drive health (gray, says so), drive age, reading age |

  A drive behind a USB bridge that passes S.M.A.R.T. through is
  judged as what it reports.
- Drive age (STA-26): years since `devices[].manufactured` in
  the fleet layout, against `[service_life]` by kind (hard disk
  yellow from 7 years, red from 10; SSD 8 and 12; unknown kind 7
  and 10). A year or month counts from its start. Without a
  date the line is gray and says what to add. An error-free
  drive past its service life is red.
- Power-on hours of a hard disk (STA-29): yellow from 40,000,
  red from 60,000. Bad sectors (reallocated + pending +
  uncorrectable): yellow from 1, red from 50.
- Unusual readings (STA-28) are yellow lines labeled
  "Unexpected reading": wear or spare outside 0 to 100, a
  temperature outside 0 to 90 C, wear, terabytes written or
  power-on hours that went down since the reading before,
  power-on hours that rose by more than the time between two
  readings plus a day, wear that rose more than 10 points in
  under two days, a reading dated over an hour in the future,
  free space larger than its file system.
- All of these limits can be set per node or drive in
  `[[drive]]` (`service_life`, `power_on_hours`, `bad_sectors`).

Checked on Linux: `wearctl snapshot` with a stand-in smartctl
replaying the committed outputs of real drives (NVMe, HGST hard
disk, SATA SSD) plus one unreadable drive with a date, then
`fleetctl status` on that store. Not checked: real drives, SAS
drives (ISSUE-3: not parsed, so they have no kind), macOS.
Not built: SATA SSD wear from vendor attributes; a manufacture
date for a drive that is in no fleet layout.

#### Free space on APFS (step 056, ISSUE-12)

Reported by max: volumes of one APFS container showed 80% to
100% free while the container had 5%, and a read-only toolchain
image showed as needing action. Now an APFS volume's percent
free is available / container size, the volumes of one container
(same size, same free) give one line, on the data volume when
there is one, and mounts under `/private/var/run/` are not
judged. Tested with the numbers from the report; not re-run on a
Mac.

#### Saga 9 step 3 as built (step 053)

- Status tab per system (STA-7): the Status view has a tab
  strip, "Fleet" and one tab per node with its level
  (`#/status?node=<name>`; a card's name links to it). The tab
  is one table, worst first: level, indicator, what it is of,
  value, the limits it was judged by, when it was measured, and
  what to do, with a link for yellow and red lines. How the hub
  reaches the node is its first row. On a narrow screen each
  indicator is a block instead of a table row.
- New indicators, all with limits in the thresholds file:
  drive temperature (STA-16, `[temperature]` 60/70 C, per-drive
  override), memory available (STA-18, `[memory]` 15/5 percent;
  Linux only, unknown on macOS), swap in use (`[swap]` 50/90
  percent; no line without swap), load per CPU (STA-19, `[load]`:
  yellow by the 1-minute average at 1.0, red by the 15-minute
  average at 2.0), GPU memory free and GPU temperature per GPU
  (STA-20, `[gpu_memory]` 10/3 percent, `[gpu_temperature]`
  80/90 C; no lines without a GPU source), model servers
  (STA-21: yellow when running but not answering past its start
  time, red when its program ended; a stopped server has no
  line), TLS certificate (STA-23, `[certificate]` 30/7 days; no
  line without TLS).
- Memory, swap, load, GPUs and model servers are looked at when
  the status is asked for, not at the node's last scan.
- A fifth crate in `fleet-models`, `host-status`, judges these
  and adds them to the status `node-status` makes; it sits
  there because it reads GPU and model server types.
  `fleet-tls` reads a certificate's expiry. `fleetctl status`
  prints the same lines.

Checked on Linux: hub and nodes as real programs with a
stand-in `nvidia-smi` replaying the committed sample, two
stand-in model servers (one ended, one silent), a certificate
from `fleetctl tls cert`; the tab in Chromium at desktop width
light and dark and at phone width. Not checked: a real GPU, a
real model server, macOS (swap and load parsing are tested from
sample text only), Safari, Firefox. Not built: STA-10, STA-15,
STA-17, STA-22, STA-24, STA-25; memory available on macOS.

#### Drive and file system names (step 076, SYS-9)

New crate `wear-telemetry/crates/drive-labels` (the fifth and
last that component may hold): `linux` reads udev's
`/dev/disk/by-label` and finds what belongs to a drive in
`/sys/class/block` (partitions, then holders, so LUKS and LVM
are followed); `macos` reads "Volume Name" from `diskutil info
<mount point>`; `lookup` answers by file system or by drive.
No JSON and no shell: two directories are read and one program
is run with an argument array.

`FileSystem.label`, `DriveWear.labels` and `Indicator.name`
carry it. The data keeps "none" as absent or empty; only what
is shown says `*no-label*`. A name is never made up from a
model or a mount point.

A Mac's internal drive (step 090): its APFS volumes are mounted
from a synthesized disk (`disk3s1`), not from `disk0`. The
same `diskutil info` text has an "APFS Physical Store" line
(`disk0s2`); a volume counts as on the drive that holds its
store. Volumes mounted under `/System/Volumes/` are the
system's, not the owner's, and do not name the drive. To be
checked on a real Mac by `max-drive-label-check`.

Known limits: a
Linux file system that is not mounted still names its drive,
a Mac volume that is not mounted does not; the macOS path is
tested only on written `diskutil` text, not on a Mac.

#### Trend lines (step 059, STA-10)

- The system status tab has a Trend column: a small line of
  the stored history behind an indicator, scaled to its own
  range, with its first and last values in words ("116 to 46.7
  GiB free over 41 days"); pointing at it reads out the nearest
  day. Wear used and terabytes written per drive come from the
  snapshot store; free space per file system comes from a new
  history.
- Free-space history: the node manager appends a reading per
  file system to one TOML file at each scan, at most once an
  hour, and drops readings older than 90 days. The file is
  `state/space-history.toml` under the directory `fleetctl
  serve` runs in (`[status] space_history` moves it; `state/`
  is gitignored). A damaged file is reported as a problem and
  left alone. `[status] thresholds` is now optional.
- A trend has one point a day (the last of each day) over the
  90 days before its newest point, and needs two points.
- Only `fleetctl serve` records; `fleetctl status` and
  `fleetctl system` read.

Checked on Linux with real programs and Chromium (desktop light
and dark, phone width, pointer hover), with a hand-written
40-day history file and a made-up snapshot store. Not checked:
macOS, a history that grew by itself over days, Safari, Firefox.
Not built: trends on the fleet cards, trends for memory or load.

## Per-node work [OPEN, IN PARALLEL]

Work that must run on a particular machine is a saga step
reserved for that machine (`agentrail status` shows `[r]`).
Each machine's agent does its own steps and records them with
`agentrail close <slug>`; the rules are in CLAUDE.md ("Per-node
work"). The machines can work at the same time; the only order
is within a row, left to right, and the hub last.

| Machine | Steps, in order |
| --- | --- |
| large12 (Arch, hub) | `large12-fleet-node`, `large12-wear-baseline`, `large12-fleet-hub` (after the other machines' `-fleet-node` steps), `large12-models-config`, `large12-browser-tests`, `large12-tls-ca`, `large12-tls-files`, `large12-tls-check` |
| beast48 (Arch) | `beast48-fleet-node`, `beast48-wear-baseline`, `beast48-fleet-hub`, `beast48-models-config`, `beast48-browser-tests`, `beast48-tls-files`, `beast48-tls-check` |
| max (Mac) | `max-macos-fixtures-and-tests`, `max-fleet-node`, `max-wear-baseline`, `max-session-catalog-check`, `max-fleet-hub`, `max-models-config`, `max-browser-tests`, `max-tls-files`, `max-tls-check` |
| super (Mac) | `super-macos-tests`, `super-fleet-node`, `super-wear-baseline`, `super-fleet-hub`, `super-models-config`, `super-browser-tests`, `super-tls-files`, `super-tls-ca-spare`, `super-tls-check` |

The `-fleet-hub` steps make every machine able to serve the
console (`docs/fleet-setup.md`, "Every machine a hub"); each
needs the other three node managers answering first. large12's
also covers terminals and TLS.

The `-browser-tests` steps check the console in a real browser
on each machine, driven by that machine's agent through the
Claude in Chrome extension: `docs/browser-tests.md` is the
script (read-only cases; results in
`docs/<host>/browser-tests.md`, failures in `docs/issues.md`).
They come after that machine's `-fleet-hub` step and can be run
again after any update.

#### TLS rollout (decided 2026-12-27)

Terminals are enabled on all four machines over plain HTTP; TLS
closes that. The fleet CA lives on large12 and its key never
leaves that machine. In order:

1. `large12-tls-ca`: create the CA, issue the four
   certificates, commit only the public `config/fleet-ca.crt`,
   write the copy commands in `docs/large12/tls.md`.
2. The owner copies each machine's certificate and key to it
   (`~/.config/fleetctl/<host>.crt`, `<host>.key`).
3. `<host>-tls-files` on each machine: confirm the files, change
   nothing.
4. `fleet-tls-cutover` (coordinating session, after the owner
   confirms all four): one commit that turns TLS on in every
   node configuration and every hub.
5. Each machine pulls and restarts; `<host>-tls-check`. A hub
   shows a machine offline until both have restarted.
6. The owner imports `config/fleet-ca.crt` into each browser.

Cutover done 2026-12-28 (step 069-fleet-tls-cutover), on the
owner's word that all four machines have their files (the
`<host>-tls-files` steps were not yet closed in the saga): every
node configuration names its certificate and key, every hub URL
is `https://`, and both hubs trust `config/fleet-ca.crt`. Each
machine switches when it pulls and restarts; until both ends
have restarted, a hub shows that machine offline. A machine
whose certificate or key is missing refuses to start and says
which file. The spare copy of the CA on super will be set up
later (owner, 2026-12-28); `super-tls-ca-spare` stays open until
then.

No second CA. If large12's CA key is lost, nothing stops
working: the issued certificates stay valid until they expire
(820 days). Recovery is a new CA, four new certificates, and
importing the new CA in each browser. A second CA would have
to be trusted by every hub and browser as well, which doubles
what must be protected for no gain at this size.

A spare copy, by the owner's choice: the owner copies large12's
`~/.config/fleetctl/ca/` directory to super as
`~/.config/fleetctl/ca-spare/` (mode 700, key mode 600). It is
the same CA, kept for recovery only; nothing is issued from it
while large12's exists. `super-tls-ca-spare` checks it is there
and matches.

The `-wear-baseline` steps are the per-machine half of step 009;
when all four are closed, the coordinating session writes
`docs/fleet-wear.md` and completes 009. Machines not listed here
(other Arch servers) get their own steps the same way:
`agentrail add --slug <host>-fleet-node ...` then
`agentrail reserve <host>-fleet-node --for <host>`.

The coordinating session keeps the unreserved steps: 009 to 013
(Saga 1) and whatever Saga 7 and 8 work is added next.
