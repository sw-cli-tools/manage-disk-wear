# Changes

Every commit, newest first, grouped by day; merge commits are left
out. Times are Pacific, as committed.

Categories: `feat` new capability, `fix` a bug or wrong behavior,
`docs` documentation, `config` a node's configuration, `plan` saga
planning, `chore` agentrail bookkeeping (a step recorded as done).


## 2027-01-02

- 09:53 `feat` console: the logo at the top left, before the title
- 09:51 `fix` console: About shows the LICENSE link as a link
- 09:49 `feat` console: the Look up list is sorted A to Z
- 09:41 `feat` console: Look up a stat across every system; an About dialog
- 09:19 `chore` step 095-max-swap-status: record completion
- 09:18 `feat` status: swap green when unused, yellow up to half, red above half
- 09:12 `docs` README: intro, screenshots, summary, status, build, usage, copyright, license
- 09:03 `chore` step 094-max-readme-screenshots: record completion
- 09:03 `docs` README: a screenshot of each console view
- 08:58 `chore` step 093-max-favicon: record completion
- 08:58 `feat` console: the icon as a small logo at the top right of every view
- 08:57 `feat` console: a colorful favicon, a magnifier over many colored things

## 2027-01-01

- 08:31 `feat` beast48: the hub reaches max, large12 and super by .local name
- 08:26 `config` max: reach the hub's nodes by name, not DHCP address

## 2026-12-30

- 20:47 `chore` step 090-max-list-counts: record completion
- 20:46 `feat` console: Projects and Models count rows per host, and number them
- 20:09 `plan` saga: give large12-state-write-fix its own number
- 20:09 `chore` step 090-mac-internal-drive-label: record completion
- 20:09 `feat` name a Mac's internal drive by its volumes (APFS physical store)
- 16:09 `chore` steps 084, 085, 086, 089 (max): record completion
- 16:07 `feat` fleet: judge nodes by a compatibility number; skip builds with no code
- 15:55 `config` max: updating from the console's Update button on
- 15:47 `chore` step 088-large12-update-restart-check: record completion
- 15:47 `chore` steps 068-super-tls-files, 074-super-tls-ca-spare: record completion
- 15:47 `docs` docs/super/tls.md: certificate, https serving and CA spare checked on super
- 15:46 `config` super: updating from the console's Update button on
- 15:17 `chore` step 087-large12-fleetctl-update: record completion; step 088-large12-update-restart-check
- 15:16 `feat` large12: [update] section, so the Update button and fleetctl update restart this node themselves
- 15:02 `config` beast48: updating from the console's Update button on
- 14:56 `feat` console: an Update button per node in Systems, through the hub
- 14:52 `feat` status: each node reports its build; the hub flags node or hub behind
- 14:38 `feat` fleetctl update: update this node from the command line
- 14:37 `feat` self-update: a node can update itself (/v1/update), off by default
- 14:35 `docs` docs/issues.md: ISSUE-14, large12's sandbox was only removed later
- 14:28 `feat` node: answer within seconds of a start; sizes fill in after
- 14:18 `chore` steps 082-max-terminal-colors, 083-max-terminal-recent: record completion
- 14:18 `docs` docs/max/terminal-colors.md: colors and recent-use checks
- 14:15 `feat` console: hosts take named colors (red, green, blue, yellow, ...)
- 14:14 `feat` console: Alt+Shift+Down goes back to the last session used
- 14:11 `feat` console: the Terminal picker sorts by recent use by default
- 14:09 `feat` console: color hosts (italic) and projects (bold) in the Terminal view

## 2026-12-29

- 17:33 `chore` steps 045-beast48-models-config, 081-beast48-snapshot-mode: record completion
- 17:33 `fix` wear store: files stay readable whatever the writer's umask (ISSUE-17)
- 15:48 `docs` docs/super/apple-gpu.md: Apple GPU telemetry checked on super
- 15:39 `chore` step 080-max-apple-gpu-memory: record completion
- 15:39 `docs` docs/max/apple-gpu.md: GPU memory in the console
- 15:31 `feat` gpu: on a Mac, show memory allocated to the GPU, not memory in use
- 15:29 `feat` gpu: Apple silicon GPU memory in use (ioreg) of Metal's recommended limit
- 15:13 `chore` step 079-max-apple-gpu: record completion
- 15:13 `docs` docs/max/apple-gpu.md: console check
- 15:05 `feat` gpu: Apple silicon telemetry from macmon and ioreg, without root (GPU-2, D-4)
- 14:49 `fix` beast48: models configuration, real nvidia-smi fixtures and test
- 14:28 `chore` step 077-large12-state-write-fix: record completion
- 14:28 `feat` models view: screen-scrape the model each GPU process serves
- 14:15 `fix` large12 fleetctl.service: follow ISSUE-14 (no sandbox, KillMode=process)
- 14:13 `feat` fleetctl.service: allow writes to the state directory
- 12:16 `chore` step 078-max-terminal-clipboard: record completion
- 12:16 `feat` console: a copy the browser holds back finishes on the next click or key; clipboard checked on max
- 12:10 `fix` console: copy and paste through the browser clipboard (ISSUE-16)
- 12:09 `docs` docs/issues.md: ISSUE-16 no copy and paste in the Terminal view; step max-terminal-clipboard
- 11:56 `chore` step 077-max-terminal-picker: record completion
- 11:56 `docs` docs: terminal picker checked in Chrome on max; ISSUE-15 fixed
- 11:31 `fix` console: session picker with search, filters and sort (ISSUE-15, PTY-6)
- 11:27 `docs` docs/issues.md: ISSUE-15 Terminal session list closes on refresh; step max-terminal-picker

## 2026-12-28

- 10:42 `fix` super: launchd starts fleet-launch, which runs fleetctl (ISSUE-9)
- 10:36 `chore` step 072-max-tls-check: record completion
- 10:36 `docs` docs/max/tls.md: browser trusts the fleet CA on max (UC-02 passes)
- 10:29 `fix` beast48: TLS check so far; ISSUE-14 fixed here
- 10:25 `chore` steps 067-max-tls-files, 075-max-fleetctl-launcher: record completion
- 10:25 `docs` docs/issues.md: ISSUE-9, fleet-launch keeps Local Network permission across rebuilds
- 10:25 `docs` docs/max/tls.md: max's TLS files checked; serving https
- 09:09 `chore` step 076-drive-labels: record completion
- 09:09 `feat` show the owner's name for drives and file systems (SYS-9)
- 08:47 `feat` beast48: hub over all four nodes; service without the sandbox
- 08:47 `chore` step 066-beast48-tls-files: record completion
- 08:47 `feat` beast48: TLS files checked

## 2026-12-27

- 18:20 `plan` saga: give max-fleetctl-launcher its own number (075)
- 18:20 `chore` step 069-fleet-tls-cutover: record completion
- 18:20 `feat` TLS cutover: every node serves https, every hub trusts the fleet CA
- 12:00 `docs` docs/tls-runbook: note max and super are macOS (home /Users/mike)
- 11:51 `docs` docs/tls-runbook.md: the owner's ordered copy commands
- 11:48 `feat` fleet-launch: a launcher built once, so macOS Local Network permission survives fleetctl rebuilds
- 11:25 `feat` issues: systemd sandbox breaks terminals and the hub cache
- 11:21 `chore` step 032-beast48-wear-baseline: record completion
- 11:21 `feat` beast48: first stored wear snapshots noted in the baseline
- 11:17 `chore` step 064-large12-tls-ca: record completion
- 11:17 `chore` step 064-large12-tls-ca: fleet CA and per-node certificates issued
- 11:16 `plan` TLS plan: a spare copy of the CA on super, checked by its own step
- 11:15 `plan` plan the TLS rollout: CA on large12, steps per machine, one cutover commit
- 11:14 `feat` super: name Homebrew tmux for terminals under launchd
- 11:12 `feat` beast48: wear baseline entry and fleet layout for wearctl
- 11:12 `chore` step 028-beast48-fleet-node: record completion
- 11:12 `fix` ISSUE-6: beast48 service installed; terminal sandbox question
- 11:03 `docs` docs/issues.md: ISSUE-9, Local Network permission lost on every Mac rebuild
- 11:01 `feat` max: name Homebrew tmux for terminals under launchd
- 10:58 `feat` enable browser terminals on large12, beast48, max and super
- 10:57 `feat` browser-tests: what each machine's configuration allows today
- 10:56 `plan` browser use cases per machine, and a reserved step for each
- 10:54 `chore` step 059-fleet-status-trends: record completion
- 10:54 `feat` status: trend lines for wear, writes and free space (STA-10)
- 10:39 `feat` beast48: run fleetctl from ~/.local/fleetctl, as large12 does
- 10:37 `chore` step 048-super-models-config: record completion
- 10:37 `feat` super models: config/models/super.toml, inventory findings
- 10:35 `chore` step 058-super-wear-snapshots: record completion
- 10:35 `docs` docs/issues.md: ISSUE-12, fleetctl status on super
- 10:35 `feat` super: fleet layout config/fleets/super.toml; [wear] snapshots on
- 10:33 `chore` step 031-large12-wear-baseline: record completion
- 10:33 `chore` step 031-large12-wear-baseline: fresh capture, TOML snapshots live
- 10:31 `fix` max: fleet layout config/fleets/max.toml; ISSUE-12 status update
- 10:30 `feat` max hub: drop stale large12 comment
- 10:29 `chore` step 057-tmux-socket-name-check: record completion
- 10:29 `fix` refuse a tmux socket given as a path; verify a server's session after start (ISSUE-13)
- 10:08 `chore` step 053-fleet-status-system-tab: record completion
- 10:08 `feat` status: a tab per system, and memory, load, GPU, server, certificate indicators
- 09:20 `chore` step 027-large12-fleet-node: record completion
- 09:18 `chore` step 056-fleet-status-apfs-space: record completion
- 09:18 `fix` status: judge APFS free space by the container (ISSUE-12)
- 09:18 `feat` max hub: add super, beast48 and large12
- 09:17 `chore` step 054-fleet-status-drive-kinds: record completion
- 09:17 `feat` status: indicators by drive kind, drive age, unusual readings (Saga 9)
- 09:12 `chore` step 055-wearctl-snapshot: record completion
- 09:12 `feat` wearctl snapshot: append one reading per drive to the snapshot store
- 09:09 `feat` max: bind the node manager to 0.0.0.0; hub reaches max by loopback
- 09:07 `feat` beast48: bind the node manager to 0.0.0.0
- 09:07 `feat` max: hub over max alone (step max-fleet-hub, first part)
- 09:01 `docs` docs/issues.md: ISSUE-12 fleetctl status on max
- 09:00 `chore` step 052-fleet-status-overview: record completion
- 09:00 `feat` fleet console: Status view, the whole fleet on one page (Saga 9 step 2)
- 08:29 `chore` step 051-fleet-status-rules: record completion
- 08:29 `feat` status indicators: wear rate, thresholds, levels, fleetctl status (Saga 9 step 1)
- 08:14 `chore` step 047-max-models-config: record completion
- 08:14 `feat` max models: config/models/max.toml, inventory and macmon findings
- 08:12 `chore` step 042-max-session-catalog-check: record completion
- 08:12 `docs` docs/issues.md: ISSUE-10 session catalog on max, ISSUE-11 checklist
- 08:12 `fix` session-catalog: real macOS ps fixture from max
- 08:09 `plan` plan: status indicators (Saga 9) as requirements and three steps
- 08:08 `chore` step 050-fleet-session-launch: record completion
- 08:08 `feat` fleet console: launch an agent session with a declared CLI and model (Saga 8 step 3)

## 2026-12-26

- 18:19 `chore` step 049-fleet-models-servers: record completion
- 18:19 `feat` fleet-models: model servers with start, stop and status (Saga 8 step 2)
- 18:01 `chore` step 044-fleet-models-inventory: record completion
- 18:01 `feat` fleet-models: model inventory and GPU telemetry, with a Models view (Saga 8 step 1)
- 17:49 `chore` step 043-fleet-console-clean: record completion
- 17:49 `feat` fleet console: build cleanup from the Projects view (Saga 7 step 7)
- 16:26 `chore` step 038-fleet-session-catalog: record completion
- 16:26 `feat` session-catalog: agent and model per tmux session, declared or detected (Saga 7 step 6)
- 16:24 `chore` step max-wear-baseline: record completion
- 16:24 `docs` docs/max/wear-status.md: baseline entry for step 009
- 16:24 `chore` step max-fleet-node: record completion
- 16:24 `feat` max node manager: LAN bind with token, launchd agent
- 16:21 `chore` step 036-super-macos-tests: record completion
- 16:21 `docs` docs/issues.md: super macOS 27.2.1 check (ISSUE-7, ISSUE-8)
- 16:17 `chore` step 034-super-wear-baseline: record completion
- 16:17 `docs` docs/issues.md: ISSUE-4, Apple power_on_hours counts active time
- 16:17 `feat` super: wear baseline entry (fleet-wear-baseline)
- 16:16 `chore` step 030-super-fleet-node: record completion
- 16:16 `docs` docs/issues.md: ISSUE-8, super node manager bring-up findings
- 16:16 `feat` super: node manager on the LAN with a token; launchd agent
- 16:13 `chore` step max-macos-fixtures-and-tests: record completion
- 16:13 `fix` node-facts: real macOS fixtures from max; macOS gate results
- 16:13 `config` config/nodes/large12.toml: hub + LAN serve; deploy: real large12 unit
- 16:13 `feat` beast48: serve the LAN with a token; systemd unit; bring-up findings
- 15:33 `docs` AGENTS.md: per-node work rules, same as CLAUDE.md
- 15:33 `plan` saga: per-node steps reserved for each machine; parallel-work rules
- 15:31 `chore` step 026-fleet-tls: record completion
- 15:31 `feat` fleet-tls: HTTPS for node managers and hubs; fleetctl tls (Saga 7 step 5)
- 14:50 `chore` step 025-fleet-console-terminal: record completion
- 14:50 `feat` fleet-console: terminal relay and Terminal view (Saga 7 step 4)
- 14:41 `chore` step 024-fleet-pty-serve: record completion
- 14:41 `feat` fleet-node: pty-serve crate; /v1/terminal and /v1/sessions (Saga 7 step 3)
- 13:24 `chore` step 023-fleet-console-ui: record completion
- 13:24 `feat` fleet-console: hub API and web UI; hub mode in fleetctl serve (Saga 7 step 2)
- 13:21 `config` config/nodes/beast48.toml: this node's fleetctl configuration
- 13:18 `chore` step 022-fleet-hub-store: record completion
- 13:18 `feat` fleet-console: hub-store crate and hub types (Saga 7 step 1)
- 13:13 `chore` step 021-fleetctl-clean: record completion
- 13:13 `feat` fleet-node: build-clean crate and fleetctl clean; projects totals and sort
- 13:09 `config` config/nodes/max.toml: this node's fleetctl configuration
- 13:06 `chore` step 020-fleet-missing-snapshots-dir: record completion
- 13:06 `feat` fleetctl system: a missing snapshots directory is an empty store
- 13:00 `config` config/nodes/large12.toml: this node's fleetctl configuration
- 12:56 `chore` step 019-fleetctl-serve: record completion
- 12:56 `feat` fleet-node: node-api crate and fleetctl serve (Saga 6 step 5)
- 12:52 `chore` step 018-fleet-node-facts: record completion
- 12:52 `feat` fleet-node: node-facts crate and fleetctl system (Saga 6 step 4)
- 12:47 `chore` step 017-fleetctl-projects: record completion
- 12:47 `feat` fleet-node: fleetctl projects (Saga 6 step 3)
- 12:45 `chore` step 016-fleet-saga-read: record completion
- 12:45 `feat` fleet-catalog: saga-read crate, saga status on placements (Saga 6 step 2)
- 12:44 `chore` step 015-fleet-project-scan: record completion
- 12:44 `feat` fleet-catalog: catalog types and read-only project scan (Saga 6 step 1)
- 12:40 `chore` step 014-fleet-console-features-doc: record completion
- 12:40 `docs` docs/features.md: fleet console feature list, design, and roadmap

## 2026-12-20

- 19:11 `docs` docs/wear-summary.md: fleet wear overview of reported hosts
- 16:51 `fix` large12: corrected NVMe TB entry for ISSUE-1
- 16:48 `chore` step 009-fleet-wear-baseline: mark in progress (beast48 portion done)
- 16:48 `fix` beast48: corrected NVMe TB entry for ISSUE-1 (fleet-wear-baseline)
- 16:43 `docs` docs: add super wear-status report (first capture)
- 16:36 `chore` step 008-mac-wear-capture: record completion, transcript, trajectory
- 16:36 `feat` wearctl capture: wear-status entries on macOS and Linux
- 16:32 `chore` step 007-nvme-data-unit-fix: record completion, transcript, trajectory
- 16:32 `fix` Fix NVMe data unit conversion: 512,000 bytes, not 256 MB
- 16:30 `plan` saga: insert 008-fleet-wear-baseline after the data-unit fix
- 16:28 `plan` saga: insert 009-sas-drive-support before wearctl-cli
- 16:27 `chore` step 006-fleet-issues-doc: record completion, transcript, trajectory
- 16:27 `docs` docs/issues.md: shared list of fleet wear-status issues
- 16:25 `chore` step 005-max-wear-status: record completion, transcript, trajectory
- 16:25 `feat` max wear status: first capture of the internal Apple NVMe SSD
- 16:22 `chore` step 004-beast48-wear-status: record completion, transcript, trajectory
- 16:22 `fix` beast48 wear status: first capture, SAS bullet shape, live sata-ssd fixture
- 16:21 `plan` agentrail: refresh briefing after instructions apply
- 15:01 `chore` step 003-wear-store: record completion, transcript, trajectory
- 15:01 `plan` Saga 1 step 3: wear-store series history, pruning, index; live large12 data
- 14:53 `chore` step 002-smart-probe: record completion, transcript, trajectory
- 14:53 `plan` Saga 1 step 2: smart-probe parses NVMe, ATA, and USB-bridge telemetry

## 2026-12-15

- 17:09 `chore` step 001-telemetry-scaffold: record completion, transcript, trajectory
- 17:09 `plan` Saga 1 step 1: wear-telemetry scaffold
- 16:46 `feat` Bootstrap agentrail saga linux-telemetry with docs/plan.md
- 16:28 `docs` 1st
