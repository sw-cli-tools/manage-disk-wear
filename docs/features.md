# Fleet console -- features

Status: Saga 6 is built (`fleetctl projects`, `fleetctl system`,
`fleetctl serve`), so is build cleanup as a command
(`fleetctl clean`, CLN-1..4), and so are the hub and three web
views: Projects, Systems, and Terminal (PTY-1..4, PTY-6, over
tmux), TLS, and the session catalog (CAT-3, CAT-7, and the
command-line part of CAT-4: agent and model per tmux session,
declared or detected), build cleanup from the Projects
view (CLN-2..4), and the model inventory with NVIDIA GPU
telemetry in a Models view (LLM-1, LLM-2, GPU-1), and model
servers with start, stop and status (LLM-3..5), launching an
agent session with a declared CLI and model (PTY-5, CAT-6),
and the status indicators with the fleet Status page and a tab
per system (STA-1..14, STA-16, STA-18..21, STA-23,
STA-26..29);
everything else here is design. `docs/plan.md` says what is done and what is next. This document
describes the web front-end for managing projects across the Mac
and Arch Linux systems, the node manager that backs it, and the
features considered for later. `docs/plan.md` stays the normative
roadmap; its "Sagas 6-8" section schedules what is described here.

Feature ids (`SYS-1`, `PRJ-3`, ...) are stable handles: saga step
prompts, tests, and commit messages cite them so every shipped
behavior traces back to a line in this file.

## 1. Purpose

The fleet runs many projects at once. Each project has a checkout
on one or more systems, usually one AI coding agent working an
agentrail saga, a model behind that agent (cloud or local), and a
build tree that grows without limit. Today the only way to know
what is running where is to SSH around and look.

The first goal of this repository is to keep write-heavy work off
drives that are expensive to replace (the soldered or proprietary
Mac SSDs) and on drives that are cheap to replace (removable Arch
SSDs and HDs). That decision needs three things in one place:

1. Where each project is being worked on, by which agent CLI and
   model, at which saga step.
2. What each system's drives look like: wear, free space, and how
   much of the used space is rebuildable build output.
3. A way to act: open a terminal on any system, clean a build
   tree, start or stop a local model server.

The fleet console is that place. all-together-now (ATN) solves a
different problem: it coordinates several agents inside one
effort, with message routing, a shared wiki, and many terminals
on screen at once. It is used here as a working reference for one
thing it already does, serving PTYs that a Rust server owns to
terminals in a browser, and not as a base to extend. The fleet
console tracks every project on every system, treats the machines
themselves (drives, file systems, GPUs, models) as first-class,
and normally shows one terminal at a time.

The repository is named for its first goal. If the console grows
past disk wear the repository may be renamed; component and
binary names here (`fleet-*`) are chosen not to depend on it.

## 2. Vocabulary

| Term         | Meaning |
| ------------ | ------- |
| node         | One system: a Mac, an Arch Linux machine, or a cloud VM |
| node manager | The daemon on a node (`fleetctl serve`). Owns that node's facts, PTYs, and actions |
| hub          | A node manager that also serves the web UI and aggregates the other nodes |
| project      | One repository, identified by its normalized git remote URL (fallback: directory name) |
| placement    | One checkout of a project: (project, node, path) |
| session      | One tmux session on a node, usually an agent CLI working in a placement |
| catalog      | The fleet-wide set of placements and sessions with agent, model, and saga/step |
| model server | A long-running local process serving one model (LLM, TTS, image, video) |

## 3. Architecture

```
  browser (LAN client, one hub at a time)
     |  HTTPS or HTTP on the LAN: JSON + WebSocket
     v
  +---------------------------+        +---------------------------+
  | hub: large12 (Arch, 24x7) |        | hub: super (Mac, 24x7)    |
  |  web UI + aggregator      |        |  web UI + aggregator      |
  |  node manager             |        |  node manager             |
  +------------+--------------+        +-------------+-------------+
               |   JSON pull + WebSocket relay       |
       +-------+-------+---------------+-------------+
       v               v               v
  +---------+     +---------+     +----------+
  | max     |     | beast48 |     | cloud VM |   ... every node runs
  | node    |     | node    |     | node     |       a node manager
  | manager |     | manager |     | manager  |
  +---------+     +---------+     +----------+
   tmux, PTYs, project scan, wear snapshots, models, GPU
```

Three rules shape everything else:

- **Each node owns its own truth.** A node manager is the only
  writer of facts about its node (placements, sessions, drives,
  models). State is TOML on that node.
- **Hubs are caches, not authorities.** A hub pulls from every
  node manager and remembers the last answer so that powered-down
  nodes still show (with a last-seen age). Hubs never talk to each
  other and hold nothing that cannot be rebuilt by pulling again.
  This is why two hubs cannot disagree in a harmful way and why
  "connect to one hub at a time" needs no failover protocol.
- **The browser talks only to the hub.** The hub relays requests
  and terminal streams to node managers. One origin, one login,
  and nodes that the browser cannot route to (a cloud VM behind an
  SSH tunnel) still work.

Every node manager binary can act as a hub (`ARC-2`); a node
becomes one by configuration, not by installing something else.

### 3.1 Two planes (borrowed from ATN)

- **Terminal plane**: raw PTY bytes between a tmux session and an
  xterm.js terminal in the browser, over a WebSocket, relayed by
  the hub. Never parsed for state.
- **Catalog plane**: structured JSON between node managers, hubs,
  and the UI. Everything the tables show comes from here: files
  the node manager reads (`.agentrail/`, git metadata, snapshot
  TOML) and commands it runs with explicit argument arrays.

Scraping terminal output to learn what an agent is doing is ruled
out; it breaks whenever a CLI changes its screen layout.

### 3.2 Components

`components/<name>/` workspaces under the repository caps (5
crates per component, 5 modules per crate, 5 functions per
module). Proposed split:

| Component       | Crates (proposed) | Role |
| --------------- | ----------------- | ---- |
| `fleet-catalog` | `catalog-types`, `project-scan`, `saga-read`, `agent-detect` | Shared types and the read-only scanners; no network, no daemon |
| `fleet-node`    | `node-facts`, `build-clean`, `pty-serve`, `node-api`, `fleetctl` | The per-node daemon and its CLI: one binary, `fleetctl serve` is the node manager |
| `fleet-models`  | `model-inventory`, `model-serve`, `gpu-facts` | Local model listing, server control, GPU telemetry |
| `fleet-console` | `hub-store`, `hub-api`, `console-ui`, `fleet-consoled` | Aggregation, relay, and the embedded web UI |

`wear-telemetry` (Saga 1) is reused as is: the node manager reads
the snapshot store that `wearctl` writes; it does not probe drives
itself.

### 3.3 Relationship to the existing plan

`docs/plan.md` already plans an Arch worker daemon (Saga 2) and a
wear dashboard on large12 (Saga 3). They overlap with this design:

- The wear dashboard is the Systems view (`SYS-*`) of the console.
- The Arch worker's job runner is an action the node manager can
  host next to cleanup and model control.

Recommendation: one daemon per node and one web UI for the fleet.
Saga 3 is folded into `fleet-console`; Saga 2's `job-runner` stays
its own crate and is served by the node manager instead of a
second daemon. Decided 2026-12-26 (section 9, D-1).

## 4. Features

Priority: **P1** first usable console, **P2** follows, **P3**
later. Section 8 maps priorities to sagas.

### 4.1 Node manager (ARC)

| Id    | P  | Feature |
| ----- | -- | ------- |
| ARC-1 | P1 | One node manager per system: macOS (launchd), Arch Linux (systemd), cloud VM. Same binary, per-OS code behind `cfg(target_os)` |
| ARC-2 | P1 | Hub mode by configuration: serves the web UI, pulls every node in `config/fleet.toml`, caches answers in TOML with `last_seen` |
| ARC-3 | P1 | Offline nodes are normal: a pull that times out is a skip, the cached answer is shown with an offline badge and its age |
| ARC-4 | P1 | Read API first: every table in the UI is one `GET` on the node manager, usable with `curl` and from agents |
| ARC-5 | P2 | Nodes reached over an SSH tunnel or Tailscale (cloud VMs) are ordinary nodes with a different address in `fleet.toml` |
| ARC-6 | P2 | Agentless fallback: a node that cannot run the daemon is probed by a hub over SSH with a fixed command set (read-only views only) |
| ARC-7 | P3 | LAN discovery (mDNS) proposes new nodes; a node joins the fleet only when added to `fleet.toml` |

### 4.2 Terminals (PTY)

| Id    | P  | Feature |
| ----- | -- | ------- |
| PTY-1 | P1 | Open a terminal in the browser on any online node; the node manager attaches a PTY to a tmux session and streams it over a WebSocket |
| PTY-2 | P1 | Sessions live in tmux, not in the node manager: closing the tab, restarting the hub, or restarting the node manager leaves the agent running; reopening re-attaches |
| PTY-3 | P1 | List every tmux session on a node, including ones started outside the console over plain SSH, with pane working directory and foreground command |
| PTY-4 | P1 | One writer per PTY: keystrokes from all attached browsers go through one queue so input never interleaves (ATN convention) |
| PTY-5 | P2 | Launch a session in a placement from the UI with a declared agent CLI and model; the declaration is recorded in the catalog (`CAT-3`) |
| PTY-6 | P2 | One terminal on screen at a time, with a session switcher (by node or by project) and a keyboard shortcut to jump between sessions; resize follows the browser window |
| PTY-7 | P2 | Read-only attach, so watching a session cannot type into it |
| PTY-8 | P3 | Scrollback search and saved output (written to a replaceable drive, never to a Mac internal SSD by default) |
| PTY-9 | P3 | Tiled layout: several terminals side by side. Low priority; the normal use is one terminal at a time, and tmux windows and panes already cover splitting inside it |

Terminals that are not agents use the same path: a shell, `nvtop`,
`btop`, or `macmon` in a panel is just a session (`GPU-3`).

### 4.3 Catalog: who is working on what (CAT)

For each placement the catalog answers: which agent CLI, using
which model from which provider, on which agentrail saga and step.

| Id    | P  | Feature |
| ----- | -- | ------- |
| CAT-1 | P1 | Placements: the node manager scans configured roots for git repositories and records project id, path, branch, dirty flag, ahead/behind counts, and last commit date |
| CAT-2 | P1 | Saga and step: read `.agentrail/saga.toml` and the current step's `step.toml` (name, status, step number, slug, step status). Read-only, tolerant of unknown fields, never writes under `.agentrail/` |
| CAT-3 | P1 | Sessions: each tmux session is tied to a placement by pane working directory and records agent CLI (`claude`, `codex`, `antigravity`, `opencode`, other), model, provider, and where the model runs |
| CAT-4 | P1 | Declared beats detected: a session launched through the console or through `fleetctl run` carries its declared CLI and model. For sessions started by hand, a per-CLI adapter reads what it can (foreground command, the CLI's own config and flags); anything it cannot establish is shown as `unknown`, never guessed |
| CAT-5 | P1 | Distributed by construction: each node serves its own catalog; a hub merges them and marks rows from offline nodes with their age |
| CAT-6 | P2 | Model endpoints are named in TOML (`config/models.toml`): cloud providers (ChatGPT, Claude, Z.ai, others) and local models (`qwen4`, `inkling2`, `dora2`) with the node and port that serve them, so a session row links to the model server row (`LLM-4`) |
| CAT-7 | P2 | Manual annotation: set or correct agent, model, and a free-text note on a session or placement from the UI; stored on the owning node |
| CAT-8 | P2 | One project, many placements: the project page lists every checkout across the fleet and flags divergence (different branches, unpushed commits, two active sessions on one saga) |
| CAT-9 | P3 | History: a dated TOML log of session start, stop, and step changes per project, for "what worked on this last week" |

Out of scope for the catalog: sessions on claude.ai/code. They run
on Anthropic's infrastructure and write nothing to the fleet's
drives. Section 7 lists a manual link feature (`FUT-9`).

Cloud use shows up in two ways, both covered: a project whose
checkout and tools live on a cloud VM is a placement on a cloud
node (`ARC-5`); a project on a local node whose agent calls a
cloud model is a session with a cloud provider (`CAT-6`).

### 4.4 Systems view (SYS)

One page per node, plus a fleet summary.

| Id    | P  | Feature |
| ----- | -- | ------- |
| SYS-1 | P1 | Node header: OS, role (mac, arch, cloud), CPU, RAM, uptime, online or last seen |
| SYS-2 | P1 | Drives: model, size, replaceability, wear %, spare vs threshold, TB written, health, from the latest `wear-telemetry` snapshot with its capture time |
| SYS-3 | P1 | File systems: mount point, device, type, size, used, free, and which drive each sits on, so free space and wear read together |
| SYS-4 | P1 | Space by category on each file system: project sources, build output (reclaimable), models, other |
| SYS-5 | P2 | Wear forecast: velocity and projected threshold dates once `wear-forecast` (Saga 1) exists |
| SYS-6 | P2 | What runs here: sessions, model servers, and running builds on this node |
| SYS-7 | P2 | Fleet summary: every drive ranked by risk (wear velocity x replacement cost), the `docs/fleet-wear.md` table kept live |
| SYS-9 | P1 | The name the owner gave a drive or file system (a Linux file system label, a macOS volume name) beside its device wherever drives and file systems are listed; `*no-label*` where there is none, never a made-up name |
| SYS-8 | P3 | Write-rate attribution: which processes or projects are writing the most to each drive (Linux `/proc/<pid>/io`; macOS support to be investigated) |

### 4.5 Local models view (LLM, GPU)

Shown for every node with a GPU (NVIDIA on Arch, Apple silicon
unified memory on the Macs).

| Id    | P  | Feature |
| ----- | -- | ------- |
| LLM-1 | P2 | Inventory: every downloaded model under the configured model roots with path, size on disk, modified date, format (GGUF, safetensors, MLX, ...), and kind (coding LLM, chat LLM, TTS, text-to-image, text-to-video, speech-to-text, embedding) |
| LLM-2 | P2 | Roots and kinds come from TOML per node; a file the scanner cannot classify is listed as `unknown` kind, never dropped |
| LLM-3 | P2 | Model server definitions in TOML: name, model path, argument array, port, health URL, expected memory. No shell strings |
| LLM-4 | P2 | Start and stop a server per model from the UI. Each server runs in its own tmux session, so its console is one click away (`PTY-1`) and it outlives the node manager |
| LLM-5 | P2 | Server status: stopped, starting, healthy, failing; pid, port, uptime, memory and GPU memory held, and which catalog sessions use it |
| LLM-6 | P3 | Guard rails: warn before a start that would exceed free GPU memory; optional idle stop to give memory back |
| LLM-7 | P3 | Duplicate report: the same model file on several nodes or in several caches, with the space it would free |
| GPU-1 | P2 | NVIDIA telemetry from `nvidia-smi` query mode: utilization, memory used and total, temperature, power, per-process memory |
| GPU-2 | P2 | Apple silicon telemetry from a sudo-free source where one is installed (candidates: `macmon`, `mactop`; `powermetrics` needs root). Fields a source cannot provide are flagged unsupported |
| GPU-3 | P2 | "Open monitor" button: `nvtop`, `nvidia-smi -l`, or the Mac equivalent in a terminal panel, for the full live picture without reimplementing it |

### 4.6 Projects view (PRJ)

One table of every placement in the fleet.

| Id    | P  | Feature |
| ----- | -- | ------- |
| PRJ-1 | P1 | Columns: project, node, path, branch and git state, agent CLI, model, saga, step, session state, total size, build size (reclaimable), last activity |
| PRJ-2 | P1 | Search across project, node, path, saga, and step text; state lives in the URL so a view can be bookmarked |
| PRJ-3 | P1 | Sort by any column; filter by node, OS, agent CLI, model, provider, saga status, "has running session", "dirty", "has reclaimable space" |
| PRJ-4 | P1 | Group by project (all placements together) or by node |
| PRJ-5 | P1 | Disk usage per placement: on-disk size (allocated blocks, not apparent length), split into source, `.git`, and build output |
| PRJ-6 | P2 | Build output outside the checkout is still attributed: a `CARGO_TARGET_DIR` or `build.target-dir` redirect (as this repository uses) is followed and charged to the project |
| PRJ-7 | P2 | Saved filters ("Mac placements over 5 GB of build output", "sagas idle for 14 days") |
| PRJ-8 | P2 | Project page: placements, sessions, saga plan and step list, recent commits, open terminals |
| PRJ-9 | P3 | Stale project report: no commits, no session, and no file changes in N days, with archive and delete suggestions |
| PRJ-10 | P1 | Last build per checkout: each build directory carries when it was last built (newest time of the profile directory, the files beside `deps/`, and its `deps`, `.fingerprint` and `incremental` directories); Projects shows a sortable Last build column, Look up shows each node's latest. A node whose scanner predates this shows "unknown" |

Usage scans read a lot of metadata. They run on a schedule, are
cached with their scan time, and can be refreshed per placement.

### 4.7 Build cleanup (CLN)

Rust build trees are the largest reclaimable space in the fleet.
Cleanup is per placement, from the Projects table or project page,
and always shows what it would remove first.

| Id    | P  | Feature |
| ----- | -- | ------- |
| CLN-1 | P1 | Find build directories: `target/<profile>/` and `target/<triple>/<profile>/` for Rust, including redirected target dirs (`PRJ-6`) |
| CLN-2 | P1 | Levels, smallest loss first: (a) `incremental/` only; (b) keep binaries: remove `deps/`, `build/`, `incremental/`, `.fingerprint/`, `examples/` and intermediate files, keep the executables at the top of the profile directory; (c) the whole profile directory; (d) the whole `target/` |
| CLN-3 | P1 | Dry run by default: the UI lists each path and the bytes it would free, and deletes only on an explicit confirm naming the placement |
| CLN-4 | P1 | Safety: only inside configured project roots; never follows symlinks; refuses when a build holds the target's cargo lock; every deletion appended to a TOML audit log |
| CLN-5 | P2 | Bulk cleanup from a filtered Projects view ("level b on every Mac placement idle for 7 days"), still through a dry-run list |
| CLN-6 | P2 | Rebuild-cost hint next to each level: cleaning frees space, but rebuilding on the same drive writes it all again; the hint names a cheaper node when the project has a placement there |
| CLN-7 | P2 | Other rebuildable trees by configurable pattern: `node_modules/`, `dist/`, `.venv/`, `__pycache__/`, `zig-cache/`, and similar |
| CLN-8 | P3 | Stage binaries out before a full delete: copy the executables to a versioned directory and swap a symlink (the repository's existing rule), then remove `target/` entirely |

Why level (b) is safe: Cargo places a profile's final executables
at the top of `target/<profile>/` as links to (or copies of) the
files under `deps/`, so removing `deps/` leaves the executable's
data in place. The cost is a full rebuild of that profile next
time. This is pinned by a test that builds a real small crate,
cleans it at level (b), and runs the surviving executable; it has
passed on Linux and must be run on macOS (`cargo test` in
`components/fleet-node`) before level (b) is used on a Mac.

Newer Cargo lays a profile out differently: there is no `deps/`
or `.fingerprint/`; intermediates live under
`build/<package>/<hash>/`. Level (b) removes `build/` as well, so
it covers both layouts.

### 4.8 Status indicators (STA)

Requested after the first views were in use: the numbers are
there, but nothing says which of them need attention. Every
indicator below is a measured value with a level: **green**
(good), **yellow** (attention needed), **red** (action needed),
or **gray** (not measured: never green by default). Thresholds
live in TOML with the defaults proposed here, and a node can
override them per drive or per file system (a small boot volume
and a 4 TB data drive do not share a free-space rule).

| ID | Pri | Feature |
| --- | --- | --- |
| STA-1 | P1 | Drive wear used: percent of rated endurance consumed, colored by threshold |
| STA-2 | P1 | Drive wear rate: percentage points per month, from the stored snapshot history (the slope over a configurable window, default 30 days; at least two samples a day apart, else gray with the reason), colored by threshold; shown with terabytes written per month |
| STA-3 | P1 | Drive time left: months until the wear threshold at the current rate, colored by threshold; "more than 10 years" is shown as that, not as a date |
| STA-4 | P1 | File system space: percent free and bytes free for each root file system and each other file system, red when either limit is crossed, so a large drive is not green at 3% with 100 GiB free being fine, nor a small one at 20% with 2 GiB |
| STA-5 | P1 | Thresholds file (`config/status.toml`): defaults per indicator, overrides per node, drive, or mount point; a threshold that does not parse is an error naming the line, never ignored |
| STA-6 | P1 | Fleet overview page: every node on one page, one row or card per node with its worst level first, each indicator as a colored value, and a fleet line counting red and yellow; an offline node shows its last known levels grayed with their age |
| STA-7 | P1 | Per-system status tab: every indicator of one node with value, level, threshold it was judged by, and when it was measured |
| STA-8 | P2 | Level is never color alone: each has a word and a shape, for color-blind use and for the `fleetctl status` text form (exit 0 all green, 1 some yellow, 2 some red) |
| STA-9 | P2 | Each yellow or red indicator says what to do next and links to it: the cleanup dialog for a full file system, the Projects view sorted by build output for a fast-wearing drive |
| STA-10 | P3 | History: a small trend line per indicator (wear, free space) over the stored window |

Proposed default thresholds (to be tuned on the real fleet):

| Indicator | Green | Yellow | Red |
| --- | --- | --- | --- |
| Wear used | under 50% | 50% to under 80% | 80% and over |
| Wear rate | under 0.5 points a month (16 or more years per drive) | 0.5 to under 1.5 | 1.5 and over (a drive worn out inside 5.5 years) |
| Time left at this rate | over 36 months | 36 months or less | 12 months or less |
| Spare blocks | more than 20 points above the vendor threshold | 20 points above it or less | at or under it |
| File system free (root) | over 20% and over 20 GiB | 20% or 20 GiB, or less | 10% or 10 GiB, or less |
| File system free (other) | over 15% and over 20 GiB | 15% or 20 GiB, or less | 5% or 5 GiB, or less |

A value exactly on a limit takes the worse level. The GiB limits
are not applied to a file system smaller than five times the
yellow GiB limit (100 GiB by default): percent alone judges it.
"Time left" counts months until wear reaches the red limit of
"wear used" (80% by default), the point where action is due, not
until 100%.

How the wear rate is worked out: NVMe drives report wear as a
whole percentage, which stays put for months and then moves by
one, so its slope over 30 days is either zero or a jump. Bytes
written move all the time. Where a drive reports both, the rate
is the write rate over the window times the wear each terabyte
has cost this drive over its life so far; the slope of the
percentage is the fallback when a drive reports no bytes written
or is still at 0%.

A Mac's internal drive should be judged more strictly than a
replaceable Arch drive: the overrides in STA-5 exist for that
(for example red at 60% wear where the drive cannot be
replaced).

Further indicators suggested for the same pages. Each is
measurable from data the nodes already collect or can read
without new privileges:

| ID | Pri | Indicator | Yellow / red proposal |
| --- | --- | --- | --- |
| STA-11 | P1 | Node reachability: online, or time since last seen | offline over 10 minutes / over 1 day (a laptop can be marked "expected offline") |
| STA-12 | P1 | Wear snapshot age: time since the latest S.M.A.R.T. reading | over 2 days / over 7 days, since a stale reading makes every wear indicator stale |
| STA-13 | P1 | Drive health flags: S.M.A.R.T. overall status, critical warning bits, media errors | any media error / failed status or critical warning |
| STA-14 | P1 | Reclaimable build output: bytes of `target/` and similar on each file system, and its share of used space | over 25% of used space / over 50%, or enough to turn that file system's space indicator green |
| STA-15 | P2 | Writes on the wrong drive: bytes written per month to a drive marked not replaceable | over 0.5 TB a month / over 2 TB |
| STA-16 | P2 | Drive temperature from the same snapshot | over 60 C / over 70 C |
| STA-17 | P2 | Inodes free on each file system (Linux) | under 10% / under 5% |
| STA-18 | P2 | Memory available and swap in use | under 15% available / under 5%; swap: none used green, any use up to half yellow, over half red |
| STA-19 | P2 | Load: 1-minute load average per CPU | over 1.0 / over 2.0 for 15 minutes |
| STA-20 | P2 | GPU memory free and GPU temperature, per GPU | under 10% free or over 80 C / under 3% or over 90 C |
| STA-21 | P2 | Model servers: configured servers that are failing | starting past its start time / failing |
| STA-22 | P2 | Checkout hygiene: checkouts with uncommitted changes older than N days, or commits not pushed | older than 7 days / older than 30 days |
| STA-23 | P2 | Certificate expiry of the node's TLS certificate | under 30 days / under 7 days |
| STA-24 | P3 | Time since boot with a pending kernel or OS update, where the node can tell | informational only (gray or yellow) |
| STA-25 | P3 | Model library size on a not-replaceable drive | over 100 GiB / over 300 GiB |
| STA-26 | P1 | Drive age against its estimated service life, from the manufacture date recorded for the drive in `config/fleet.toml` (S.M.A.R.T. does not report one, and a date is never guessed: without it the indicator is gray and says what to add). A drive past its service life is red even when it reports no errors: an error-free 10-year-old hard disk is still due for replacement | proposal: hard disk yellow from 7 years, red from 10; SSD yellow from 8, red from 12 |
| STA-27 | P1 | Indicators chosen by drive kind and by what the drive reports. NVMe SSD: wear used, wear rate, time left, spare, media errors. SATA SSD: vendor wear attribute where present, reallocated sectors, health verdict. Hard disk: reallocated, pending and uncorrectable sectors, error log count, health verdict, power-on hours, age. Behind a USB bridge or without S.M.A.R.T.: age and free space only. An indicator a kind cannot have is not shown as gray noise; one it should have but does not report is gray with the reason | per indicator |
| STA-28 | P1 | Unusual readings are yellow, marked "unexpected", rather than trusted or dropped: a counter that went down (bytes written, power-on hours, wear), wear over 100%, spare outside 0 to 100, a temperature outside 0 to 90 C, free space larger than the file system, a reading dated in the future, a jump no drive could make between two readings | yellow, with the two values shown |
| STA-29 | P2 | Power-on hours as a second measure of age where the drive reports it | hard disk yellow from 40,000 hours, red from 60,000 |

### 4.9 History (HIS)

| ID | Pri | Feature |
|---|---|---|
| HIS-1 | P1 | The hub records key indicators over time in SQLite (`[hub] history_file`, by default `history.sqlite3` beside the cache directory; a hub on another host starts its own, empty). A point is written only when a value moved from the last recorded one by its metric's threshold, or the first time it is seen; an unchanged value writes nothing. Step metrics: free space per file system (1 GiB), build output (1 GiB), checkout count, SSD wear used (0.1 point), data written (10 GB), spare, media errors, power-on hours (24), capacities. Noisy metrics (memory, swap, load, drive temperature) are folded into one overwritten row per series and written once a day as the day's maximum and mean, each only if it moved, so the daily busy and idle cycle writes nothing. Values are stored as whole numbers in the metric's unit; percentages and rates are worked out when drawing. A series writing more than 50 points in a day has its threshold doubled. Growth: a few KB a day (a simulated busy week: 53 KB, about 24 KB of it SQLite's fixed pages) |
| HIS-2 | P1 | History graphs in the Look up dialog: one line per node (and file system or drive) in the node's color, held flat from its last point to now; free space, swap and memory as a percent of their capacity; data written with its GB a day; free space with "full in about N days" at the last 30 days' rate. `GET /api/history?metric=&node=&days=` |
| HIS-3 | P2 | Forecast status line: free space full within 60 days yellow, within 14 days red |
| HIS-4 | P3 | GPU memory in the history (it is not in the node view the hub records) |

## 5. Design rationale

**Node manager per system, not SSH from one server.** ATN reaches
remote agents with `mosh`/`ssh` from a single server. That works
for PTYs but not for the rest: project scans, usage, wear, model
inventory, and cleanup need a local process that knows the node
and can be restricted to a fixed set of actions. A local daemon
also keeps answering its own node's API when the hub is down.

**tmux under the PTY.** The node manager could own agent
processes directly, as ATN does locally. Putting tmux in between
means an agent survives a node manager upgrade, sessions started
by hand over SSH appear in the console, and the console is never
the only way in. The cost is a dependency on `tmux` on every
node, which the fleet already has.

**Hubs as stateless aggregators.** The alternative, a replicated
catalog database with a primary and a shadow, needs a split-brain
rule (Saga 5 plans one for wear state). Because every fact has
exactly one owning node, a hub only needs "pull and remember".
Two hubs may differ by one poll interval and nothing else.

**Declared over detected.** Detecting which model a running CLI
is using means reading each tool's private config and flags, which
change between releases. The console therefore prefers what was
declared at launch, uses per-CLI adapters as a best effort, and
shows `unknown` instead of a guess. This follows the repository's
telemetry rule: unsupported fields are flagged, never defaulted.

**Reading `.agentrail/` directly.** ATN treats agentrail as an
external binary. For a read-only status line across hundreds of
placements, spawning a process per placement per poll is wasteful,
and the node may not have the same agentrail version as the
project. The catalog reads the two TOML files it needs, ignores
fields it does not know, and never writes. If agentrail gains a
stable machine-readable status output, `saga-read` switches to it
behind the same types.

**Plain HTML, CSS, and JavaScript embedded in the binary.** The
UI is tables, forms, and terminals. Shipping it as static files
compiled into `fleet-consoled` (with xterm.js vendored as the one
third-party asset) means no bundler, no `node_modules`, no WASM
target tree, and a hub that works with no internet access. A
Yew/WASM front-end like ATN's remains possible later behind the
same JSON API; it was not chosen first because its build output
is exactly the kind of churn this project exists to reduce.

**One terminal at a time.** ATN's UI is built around many agent
panels (tiling, treemap, pins) because its operator watches agents
talk to each other. Here the operator picks a project from a table
and works in its terminal, so the UI spends its effort on the
tables and the switcher, and the terminal page is one full-size
xterm.js instance. Tiling is `PTY-9`, not scheduled.

**WebSocket for terminals.** ATN streams output over SSE and
sends input over HTTP posts. A terminal is a two-way byte stream
with resize events; one WebSocket per attached terminal is the
simpler contract and relays cleanly through a hub.

**TOML for state, JSON on the wire.** Unchanged from the rest of
the repository. Config, catalog caches, session declarations, and
audit logs are TOML; HTTP payloads are JSON; PTY frames are bytes.

**The console must not wear the drives it protects.** Node
managers keep live state in memory and write TOML only on change,
rate-limited. Hub caches, scan caches, and logs go to a
configured state directory, which on a Mac should be a RAM disk
or a path on an Arch drive, never the internal SSD by default.
Usage scans are read-only and scheduled, not continuous.

## 6. Non-functional requirements

| Quality           | Requirement |
| ----------------- | ----------- |
| Availability      | Any hub serves the full UI. A hub restart loses nothing but a poll. A node manager restart does not end tmux sessions or model servers |
| Reliability       | No panics on any input: unreadable repositories, malformed TOML, missing tools, and dead nodes are typed errors shown per row. Destructive actions are dry-run first and refuse on doubt |
| Security          | LAN only: bind to the private interface, token on every request, origin check on WebSockets. A terminal is a remote shell, so terminal access is a separate, stronger permission than read access. No endpoint runs an arbitrary command; actions are a fixed list with validated arguments. Tailscale or an SSH tunnel for anything off the LAN |
| Usability         | The three questions (what is where, how worn, what can be freed) are each one page. Every table sorts, filters, and deep-links. Keyboard navigation for search and terminal focus |
| Performance       | Fleet summary renders from hub cache in under a second for 20 nodes and 500 placements. Polling is incremental (a generation number per node; unchanged answers cost one small request). Terminal latency is dominated by the network, not the relay |
| Maintainability   | Repository caps hold (5 crates, 5 modules, 5 functions). One JSON contract per view, defined once in `catalog-types` and used by node, hub, and tests |
| Understandability | Each row can say where its values came from (file read, command run, declared, cached at what time) |
| Discoverability   | `GET /v1/` on any node manager lists its endpoints; the UI links every value to its source page; `fleetctl --help` covers the same actions |
| Serviceability    | `fleetctl doctor` on a node reports missing tools (`tmux`, `smartctl`, `nvidia-smi`), unreadable roots, and stale snapshots. Logs rotate onto a replaceable drive |
| Traceability      | Feature ids from this file appear in step prompts, tests, and commits. Every action (clean, start, stop, launch) is appended to a TOML audit log with time, node, user, and arguments |
| Upgradability     | Versioned API path (`/v1`); hubs tolerate nodes one version older and show the node's version; binaries are staged in a versioned directory and swapped by symlink |
| Portability       | macOS and Linux from one code base; OS-specific code behind `cfg(target_os)`; tests run from committed fixtures and never touch hardware |
| Wear              | The console's own steady-state writes are bounded and reported per node, so it can be shown not to add to the problem |

## 7. Future features

Considered, not scheduled. Roughly in order of expected value.

| Id     | Feature |
| ------ | ------- |
| FUT-1  | Placement advisor: for each Mac placement with heavy build churn, propose an Arch node with a less worn, cheaper drive, and show the wear saved |
| FUT-2  | Move a project: sync a checkout to another node, verify, start the session there, and retire the old placement, as one guided action |
| FUT-3  | Remote builds: keep editing on a Mac while `cargo` runs on an Arch worker (Saga 2 job runner), with the binary delivered back (Saga 5 artifact delivery) |
| FUT-4  | Alerts: wear threshold crossed, file system nearly full, drive temperature high, session waiting on input, saga step blocked; in the UI first, push later |
| FUT-5  | Agent status at a glance: working, waiting for a human, idle, exited, from tmux activity timestamps and agentrail step state rather than screen scraping |
| FUT-6  | Catalog over MCP: agents ask "where else is this project checked out" or "which node has free GPU memory" through read-only tools |
| FUT-7  | ATN bridge: open an ATN coordination effort from a set of catalog sessions; link the ATN wiki and message routes from the project page |
| FUT-8  | Model library management: download a model to a chosen node and drive, move models off a Mac SSD, remove duplicates (`LLM-7`) |
| FUT-9  | Web agent links: attach a claude.ai/code session URL to a project by hand so it appears on the project page beside the CLI sessions |
| FUT-10 | Token and cost view per project and provider, where the agent CLIs expose usage |
| FUT-11 | Power control: wake-on-LAN for sleeping Arch nodes, and idle shutdown that first checks for sessions and running builds |
| FUT-12 | Unpushed-work guard: before a node is powered off or a placement deleted, list commits and saga records that exist only there |
| FUT-13 | Session recording and replay onto a replaceable drive (ATN has a replay crate to learn from) |
| FUT-14 | Emacs and CLI front-ends over the same API: `fleetctl` for scripts, an Emacs mode for the Projects table and terminals |
| FUT-15 | Shared build cache across nodes (for example `sccache` on an Arch HD) to cut rebuild writes after cleanup |
| FUT-16 | Port and service registry: which model server or dev server listens where, to stop collisions across nodes |
| FUT-17 | Backup status per drive and per project, shown next to wear before any drive swap |
| FUT-18 | Per-user access levels (read, act, terminal) if the console is ever shared beyond one operator |
| FUT-19 | Phone-width layout for the summary and alerts pages |

## 8. Delivery outline

`docs/plan.md` (Sagas 6-8) holds the step tables. In short:

| Saga | Name          | Delivers | Features |
| ---- | ------------- | -------- | -------- |
| 6    | fleet-node    | Read-only node manager: placements, saga/step, file systems, wear from snapshots, usage scan, JSON API, `fleetctl` | ARC-1, ARC-4, CAT-1, CAT-2, SYS-1..4, PRJ-5, CLN-1 |
| 7    | fleet-console | Hub and web UI: Systems and Projects views, terminals over tmux, session catalog, cleanup with dry run | ARC-2, ARC-3, PTY-1..4, PTY-6, CAT-3..5, PRJ-1..4, CLN-2..4 |
| 8    | fleet-models  | Model inventory, model servers, GPU telemetry, session launch with declared model | LLM-1..5, GPU-1..3, PTY-5, CAT-6 |
| 9    | fleet-status  | Status indicators with thresholds, wear rate and time left, fleet overview page, per-system status tab, `fleetctl status`, drive age and indicators by drive kind | STA-1..9, STA-11..14, STA-26..28; then STA-15..23, STA-29 |

Saga 6 is useful alone: `curl` and `fleetctl` already answer
"what is where and how big" before any UI exists, and every later
view is a rendering of an endpoint it ships.

## 9. Decisions

Settled 2026-12-26:

| Id  | Question | Decision |
| --- | -------- | -------- |
| D-1 | Fold Saga 3 (wear dashboard) into the console and serve Saga 2's job runner from the node manager, or keep three daemons? | Fold: one daemon per node, one UI |
| D-2 | Start the console sagas now, or after Saga 1 finishes (forecast, SAS support, CLI, collector)? | Saga 6 starts now, beside Saga 1; it reads existing snapshots and needs nothing from the remaining Saga 1 steps |

Open:

| Id  | Question | Recommendation |
| --- | -------- | -------------- |
| D-3 | Plain JavaScript UI or Yew/WASM as in ATN? | Plain JavaScript first (section 5) |
| D-4 | Which Apple silicon GPU source to standardize on (`GPU-2`)? | Decided 2026-12-29 on max: `macmon pipe` for the GPU as a whole, plus `ioreg` (per-process `accumulatedGPUTime` of `AGXDeviceUserClient`) for the processes; both without root. To confirm on super |
| D-5 | TLS on the LAN, or token over HTTP plus Tailscale off-LAN? | Token over HTTP on the private interface first; TLS when a second operator or an untrusted LAN appears |
| D-6 | Should the console be able to start agents with permission-skipping flags? | No preset for it; the launch form passes exactly the arguments typed, and the audit log records them |
