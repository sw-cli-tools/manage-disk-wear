# Fleet wear-status issues

Problems found while capturing the first wear-status entries on
large12, beast48 and max (2026-12-20). Agents on any host: read
this before adding a wear-status entry, and fix your host's log
the way docs/wear-status.md allows: add a new dated entry with
correct values (and a one-line note pointing at the issue id).
Never rewrite or delete an old entry.

When you act on an issue, update its status line and the per-host
checklist here in the same commit.

Status values: open, fix queued (saga step named), fixed.

## ISSUE-1: NVMe "TB written" is 500x too high

- Status: code and formula fixed in saga step 007-nvme-data-unit-fix
  (smart-probe constant, docs/wear-status.md formula, tests pinned
  to the true large12 and max values). Corrected entries added for
  beast48 (step 009-fleet-wear-baseline) and large12 (recapture
  2026-12-20T16:50:29-08:00, checklist ticked below); max needed
  no change.
- Affected: `components/wear-telemetry/crates/smart-probe/src/nvme.rs`
  and `report.rs` (doc comments and the conversion constant),
  `docs/wear-status.md` (formula "x 0.000256 = TB"),
  `docs/large12/wear-status.md`, `docs/beast48/wear-status.md`.
- Cause: the code and docs count one NVMe data unit as
  500,000 x 512 bytes (256 MB, 0.000256 TB). The NVMe spec unit
  is 1000 x 512 bytes = 512,000 bytes (0.000000512 TB).
- Evidence: on max, raw `data_units_written` 278302746; smartctl's
  own text output (`smartctl -A disk0`) prints "[142 TB]".
  278302746 x 512,000 bytes = 142.5 TB. The old constant would
  give about 71,245 TB.
- Correct formula: TB = data_units_written x 512,000 / 10^12
  (= units x 0.000000512). Cross-check against the bracketed value
  in `smartctl -A` output.
- Corrected values for existing entries:

| Host    | Device       | Raw units  | Recorded  | Correct        |
| ------- | ------------ | ---------- | --------- | -------------- |
| large12 | /dev/nvme0n1 | 826239     | 211.5 TB  | 0.42 TB        |
| beast48 | /dev/nvme0n1 | 1930716    | 494.3 TB  | 0.99 TB        |
| max     | /dev/disk0   | 278302746  | 142.5 TB  | 142.5 TB (ok)  |

- What to do per host:
  - [x] large12: add a new entry with the correct TB written and a
    note "ISSUE-1: 2026-12-20 entry overstated TB written 500x".
    The note under the first entry ("the write rate makes weekly
    tracking worthwhile") rests on the wrong number; say so in
    the new entry. (Recaptured 2026-12-20T16:50:29-08:00: raw
    826239 units = 0.42 TB, wear 0%, 31 C.)
  - [x] beast48: recapture `smartctl -x -j /dev/nvme0n1`, record the
    raw unit count, and add a corrected entry with the same note.
  - [x] max: recorded with the correct unit; nothing to do.
- smart-probe now computes TB correctly; hand captures use the
  formula in docs/wear-status.md.

## ISSUE-2: smartctl exit 4 is normal on some drives

- Status: fixed for capture in saga step 008-mac-wear-capture:
  `smart_probe::usable_output` keeps the JSON when only bits 2-7
  are set, and `wearctl capture` uses it. The scheduled collector
  (013-arch-collector) must call it the same way.
- Affected: max (Apple NVMe, macOS) and beast48 (all four SAS
  drives). Both print complete, valid JSON and exit 4.
- Cause: smartctl's exit status is a bit mask. Bit 2 (value 4)
  means "some SMART or other ATA/NVMe command failed". On macOS
  the Error Information Log page is refused (GetLogPage code 745);
  on SAS some ATA-style commands do not apply.
- Code today: `smart-probe/src/runner.rs` returns
  `ProbeError::Failed` for any nonzero exit, keeping stdout. That
  is correct as far as it goes, but a caller that treats every
  `Failed` as "no data" would drop these drives.
- What to do: the caller should decode the bits. Bits 0-1
  (command line parse, device open) are real failures; bit 2
  alone, with parseable JSON on stdout, is a successful probe
  with a flagged warning; bit 3+ (disk failing, prefail, error
  logs) are health signals to record, not discard. Add fixtures
  and tests for exit 4 when the step that owns it runs.

## ISSUE-3: SAS (SCSI) drives have no parser or device kind

- Status: fix queued as saga step 011-sas-drive-support.
- Affected: beast48 /dev/sdb, /dev/sdc, /dev/sdd, /dev/sde.
- Cause: beast48 added a SCSI/SAS bullet shape to
  docs/wear-status.md, but `wear-store` `DeviceKind` has only
  `nvme` and `ata`, and smart-probe has `nvme.rs` and `ata.rs`
  only. No SAS fixture is committed.
- What to do: add a `scsi` device kind, a `scsi.rs` parser for
  `endurance_used.current_percent`, `scsi_grown_defect_list`, and
  `scsi_error_counter_log`, and a real SAS fixture from beast48
  (one SSD, one HDD). Suggested via `agentrail insert` before
  the wearctl CLI step.

## ISSUE-4: macOS drives differ from the Linux assumptions

- Status: partly fixed in 008-mac-wear-capture (Apple fixture,
  config/fleet-mac.toml, wearctl capture on macOS, docs). Open:
  spare-threshold handling in wear-forecast, and a scheduled Mac
  collector (no saga step yet).
- Affected: max (and any other Apple silicon Mac in the fleet).
- Findings:
  - The device is `disk0`, not `/dev/nvme0`. `smartctl --scan`
    prints an IOService path; `disk0` works and needs no sudo.
    `config/fleet.toml` only shows the Linux form.
  - `user_capacity` is absent from the JSON for the Apple SSD; size
    must come from `diskutil list physical`. Parsers must treat
    capacity as optional (flag it, never default it).
  - Apple sets `available_spare_threshold` to 99% while spare is
    100%: a 1-point drop in spare trips the NVMe critical warning.
    Forecasting should not read that as imminent failure without
    the wear and error counters.
  - The internal SSD is not replaceable, and max writes about
    23 GB per power-on hour (12% wear after 142.5 TB). That makes
    it the fleet's priority for moving churn off the drive.
  - `power_on_hours` on Apple SSDs counts active time, not
    wall-clock time (super, 2026-12-26): between the 2026-12-20
    and 2026-12-26 entries it rose by 4 while the machine stayed
    up (uptime 25 d) and wrote 133.4 GB. "GB per power-on hour"
    therefore overstates a Mac's rate, and power-on hours cannot
    date a Mac drive. wear-forecast should use snapshot
    timestamps for Mac write rates.
- Done: Apple NVMe fixture (apple-nvme.json from max) and a
  `role = "mac"` example in config/fleet-mac.toml, using
  `/dev/disk0`.

## ISSUE-5: ATA error log unknown on several SATA drives

- Status: known, documented; no fix planned.
- Affected: large12 /dev/sda and /dev/sdb (SAT bridges), beast48
  /dev/sda (Crucial BX500, direct SATA).
- Notes: these drives expose no `ata_smart_error_log`, so "log
  errors" stays `unknown` per the rules. Do not write 0.

## ISSUE-6: beast48 node manager bring-up findings

- Status: service installed 2026-12-27 and checked from large12;
  the terminal question below is open. Found in saga step
  beast48-fleet-node.
- Affected: beast48; the first three likely apply to any Arch node.
- Findings:
  - The LAN addresses are DHCP leases (`ip -4 addr show enp0s25`:
    192.168.1.180/24 and a secondary 192.168.1.179/24, both
    `dynamic`). `[serve] bind` first named 192.168.1.180, which
    left the second address unserved; it is now `0.0.0.0:7600`, so
    other nodes reach either address and a lease change does not
    break the bind. It also listens on the libvirt and docker
    bridges; every route needs the token.
  - The example systemd unit needs `User`, `WorkingDirectory`, and
    `--config` edited, and has no `RequiresMountsFor=` for a
    checkout on a separate mount (here `/data2`). The edited unit
    is `docs/beast48/fleetctl.service`.
  - `wearctl` has only the `capture` subcommand; `snapshot` is
    named in its help and in docs/wear-status.md but does not exist
    until 012-wearctl-cli. So no node can store snapshots yet and
    `fleetctl system` prints "no stored wear snapshots for this
    node".
  - smartctl needs root here (`Smartctl open device: /dev/nvme0
    failed: Permission denied`, exit 2) and sudo asks for a
    password, so an agent session cannot capture or install the
    service unattended.
  - Update 2026-12-27: `wearctl snapshot` now exists (it still
    needs root here, and has no SAS kind, ISSUE-3).
  - Expected, not tested: the unit runs with `ProtectSystem=strict`,
    `ProtectHome=read-only` and `PrivateTmp=true`. With
    `[terminal] enabled = true`, a shell or tmux server started by
    the service inherits that: file systems read-only and a
    private `/tmp`, so an existing tmux server's socket there is
    not visible. Check before relying on terminals on Arch nodes.

## ISSUE-7: fleetctl system on macOS (max) next to Disk Utility

- Status: open (found in saga step max-macos-fixtures-and-tests,
  2026-12-26). The numbers are right; the presentation misleads.
- Affected: every Mac node (max, super).
- Compared on max: `fleetctl system --config config/nodes/max.toml`
  against `diskutil apfs list disk3`, `diskutil info /`, and
  `system_profiler SPHardwareDataType SPSoftwareDataType` (the
  sources behind Disk Utility and About This Mac).
- Findings:
  - Units differ: fleetctl prints binary GiB, Apple prints decimal
    GB. Data volume used 857.4 GiB = 920.6 GB ("Capacity Consumed"
    920606380032 B); free 47.7 GiB = 51.3 GB ("Container Free
    Space" 51277119488 B). Same bytes; a reader comparing the two
    will think they disagree. Say "GiB" in the column header or
    offer decimal units.
  - One APFS container is shown as six file systems, each with SIZE
    926.4 GiB and the same FREE (/, Data, Preboot, Update, VM, and
    the unmounted-in-Finder system volumes). Disk Utility shows one
    container (994.7 GB, 94.8% used) with volumes inside it. Adding
    up fleetctl's rows overcounts 6x. Group rows by APFS container
    (device `diskNsM` shares container `diskN`).
  - 7 of 9 rows are macOS internals users never see: Preboot,
    Update, VM, Hardware, iSCPreboot, xarts, and a read-only
    cryptex mount (`/private/var/run/com.apple.security.cryptexd/
    mnt/com.apple.MobileAsset.MetalToolchain-...`, 96% full by
    design). Only `/System/Volumes/Data` carries user data. All of
    them are `nobrowse` in `mount`; hiding `nobrowse` mounts other
    than the Data volume would match Finder.
  - The Recovery volume (disk3s3, 2.5 GB) is not mounted, so it is
    missing from fleetctl but counted in the container's use.
  - Host line matches About This Mac (10 CPUs, 64 GB, uptime 2 d
    23 h), but shows "kernel Darwin 25.5.0" where Apple says
    "macOS 26.5 (25F71)", and omits the model (MacBookPro18,2).
    `sw_vers -productVersion` and `sysctl -n hw.model` give both.
- Rechecked on super (macOS 27.2.1, saga step
  super-macos-tests): `df -kP`, `mount` and `sysctl -n
  kern.boottime` have the same format as max's 26.5 fixtures, so
  no second fixture was added. Values match the raw commands:
  `/System/Volumes/Data` used 365.4 GiB, free 535.5 GiB (from df's
  KiB columns); uptime 25d 6h matches the boot
  time (Tue Dec 1 09:48:43 2026). Differences from max: the
  Recovery volume is mounted on super (`/Volumes/Recovery`,
  disk3s5), so it is listed, and a real external APFS volume
  (`/Volumes/SNDSK500SSD`, disk5s1, options `nodev, nosuid,
  noowners`) is listed correctly. The same presentation problems
  above apply: 10 rows for one internal container plus the
  external volume.
- Not checked: the Disk Utility and About This Mac windows
  themselves (compared through their command-line sources only).

## ISSUE-8: super node manager bring-up findings

- Status: open (found in saga step super-fleet-node, 2026-12-26).
- Affected: super; the launchd notes apply to any Mac node.
- Findings:
  - The first scan is slow. `time fleetctl projects --config
    config/nodes/super.toml --sort build`: 76.4 s wall, 3.1 s user,
    50.9 s system, for 35 checkouts and 193.0 GiB on disk. Under
    `fleetctl serve` the first scan took about 70 s, with
    `/v1/health` answering `"scan_ready":false` until then. Every
    restart (including a launchd KeepAlive restart, checked by
    killing the process: `runs = 2`) scans again from nothing, so
    a hub would show super offline for about a minute each time.
    The system time points at the size walk over build trees.
  - 168.6 GiB of build output sits on super's internal SSD, which
    cannot be replaced. Largest: X_eTaL-graphics 56 GiB,
    X_eTaL-extensions 52 GiB, X_eTaL-RET 17 GiB, X_eTaL-demos
    12 GiB, X_eTaL-manifolds 11 GiB (all under
    /Users/mike/github/softwarewrighter). Agent worktrees add to
    it: X_eTaL-demos's 12.6 GiB is 6.3 GiB in its own `target/`
    plus three `.claude/worktrees/*/target` trees (checked with
    `du -sk`; fleetctl counts hardlinked files once, correctly).
    This is the churn
    Sagas 4-5 are meant to move to RAM disks or Arch workers.
  - The launchd example works after three edits: the program path
    (`/Users/mike/fleetctl/current/fleetctl`, a symlink to the
    versioned directory `0.1.0-e3be325`), `--config
    config/nodes/super.toml`, and `WorkingDirectory`
    (`/Users/mike/github/sw-cli-tools/manage-disk-wear`). The
    README's `launchctl load` still works on macOS 27.2.1 (exit 0);
    `launchctl bootstrap gui/<uid>` is its current replacement.
  - The service reads its configuration from the live checkout
    through a relative path. Switching that checkout to a branch
    without `config/nodes/super.toml` would leave the service
    restarting in a loop, logging only to `/tmp/fleetctl.err.log`.
    A copy of the node file outside the checkout would avoid that.
  - Stage 2 from another machine is not done. From super, `ssh
    large12` and `ssh beast48` fail with "Host key verification
    failed" and `ssh max` with "Connection refused" (port 22), so
    no other node could run the curl checks. Checked on super's
    own LAN address instead: `/v1/health` 200 with the token, 401
    without; `/v1/projects` 200 (35 placements) and `/v1/system`
    200 (10 file systems).
  - `wearctl` has no `snapshot` subcommand (ISSUE-6), so
    `config/nodes/super.toml` leaves `[wear]` commented out.
  - Not checked: whether 192.168.1.21 is a DHCP lease (bind is
    `0.0.0.0`, so a new address does not break the listener). The
    macOS application firewall is off on super.

## ISSUE-9: max node manager bring-up findings

- Status: open (found in saga step max-fleet-node, 2026-12-26).
- Affected: max; the launchd and bind notes apply to any Mac
  laptop. Overlaps ISSUE-8 (super) on scan time and the launchd
  edits; only what differs or adds is here.
- Findings:
  - The first scan is slower than on super: `time fleetctl
    projects --config config/nodes/max.toml` took 4 min 50 s wall
    (9.2 s user, 130.1 s system) for 151 checkouts and 474.8 GiB
    on disk, 372.0 GiB of it build output. Under launchd the first
    scan of `fleetctl serve` took about 390 s; until then
    `/v1/health` says `"scan_ready":false` and data routes answer
    503. With the default `refresh_secs = 300` max would spend
    about half its time scanning, so `config/nodes/max.toml` sets
    3600. The scan only reads (`git --no-optional-locks`), so it
    adds no SSD writes.
  - `[serve] bind = "192.168.1.96:7600"`, max's current DHCP lease
    on en0, not `0.0.0.0`: max is a laptop, and a specific address
    keeps it from listening on other networks. Off the home LAN
    (or on a new lease) the bind fails and launchd's KeepAlive
    restarts it every few seconds, logging to
    `/tmp/fleetctl.err.log`. Reserve the address in the router,
    or teach serve to wait for its address.
  - Binding the LAN address leaves loopback unserved: `curl
    http://127.0.0.1:7600/v1/health` gets no connection (000).
    Tools on max itself must use 192.168.1.96.
  - The launchd example needed the same three edits as on super
    (program path through `/Users/mike/fleetctl/current`, a
    symlink to `0.1.0-485784f`; `--config config/nodes/max.toml`;
    `WorkingDirectory`). The edited agent is
    `docs/max/local.fleetctl.plist`; `plutil -lint` OK. Installed
    with `launchctl bootstrap gui/<uid>` (exit 0); `launchctl
    print` shows state running. The macOS application firewall is
    off on max, so no "accept incoming connections" prompt was seen.
  - Stage 2 checks on max's LAN address, from max itself:
    `/v1/health` 200 with the token, 401 without; after the first
    scan `/v1/system` 200 and `/v1/projects` 200 (151 placements).
    Cross-machine: from max, super's `/v1/health` answers 401
    without a token (192.168.1.21:7600), so super is reachable over
    the LAN. Not checked: max from another machine, or any tokened
    call across machines (each token stays on its own node). super
    reported port 22 refused on max (ISSUE-8); Remote Login is off.

    Update 2026-12-27: max now binds `0.0.0.0:7600` (as super and
    beast48 do), so a changed DHCP address or another network no
    longer stops the listener; loopback is served too, and the
    hub reaches max at `127.0.0.1`. Checked: 401 without and 200
    with the token on 127.0.0.1 and 192.168.1.96.

    Local Network privacy (macOS 15 and later): after each update
    the hub on max reported every other node as `Connect error: No
    route to host (os error 65)` while `curl` from a shell on max
    got 200 from all three. Cargo builds are ad-hoc signed
    (`codesign -dv`: `Signature=adhoc`, `flags=adhoc,linker-signed`),
    so each build is a new program to macOS and loses the Local
    Network permission the previous one had. Fix on the machine:
    System Settings, Privacy & Security, Local Network, turn on
    `fleetctl` (or answer the "find devices on local networks"
    prompt), then restart the agent. Expect this on every Mac after
    every rebuild until the binary is signed with a stable identity.

    Fixed 2026-12-28 with `fleet-launch` (components/fleet-launch,
    step max-fleetctl-launcher): launchd starts the launcher, built
    once (CDHash b255d0a8...), and it runs fleetctl as a child.
    Check: fleetctl rebuilt twice under it (111d352, CDHash
    d204e51c...; 9ce7558, CDHash 4268d279...); after the 9ce7558
    restart the hub's connections to all three other nodes were
    accepted (they failed only on TLS, those nodes still speaking
    HTTP) and no new Local Network entry or prompt was needed.
    Right after the switch, the 111d352 build still got "No route
    to host": the launcher had not been allowed yet. Whether it
    was allowed in System Settings before the 9ce7558 check was
    not recorded here; the owner can confirm `fleet-launch` is on
    in the Local Network list.

## ISSUE-10: session catalog on a Mac (max)

Step max-session-catalog-check, 2026-12-27, max (macOS 26.5,
tmux 3.x from Homebrew). Each CLI was started from a zsh prompt
in its own tmux session, then `fleetctl sessions --config
config/nodes/max.toml` was run. All detected; no code change.

| CLI | ps shows | Detected | --model picked up |
| --- | --- | --- | --- |
| claude | `claude --model sonnet` | yes | yes (`sonnet`) |
| codex | `codex -m gpt-5` (native binary) | yes | yes (`gpt-5`) |
| opencode | `opencode -m anthropic/claude-sonnet-4` | yes | yes (whole `provider/model`) |
| opencode | `opencode` | yes | no flag, shown as unknown |
| gemini | `node /opt/homebrew/bin/gemini --model=gemini-2.5-pro` | yes | yes (`gemini-2.5-pro`) |
| antigravity | not installed | not checked | not checked |

Notes:

- gemini shows two foreground processes per terminal: the
  `node .../gemini` line, then node re-executed as
  `.../node --max-old-space-size=32768 .../gemini ...`. Only the
  first is recognized (the runner rule looks at the second
  argument only), and it comes first in `ps` order, so detection
  works. If `ps` ever listed the re-executed one first, gemini
  would be missed. The COMMAND column (tmux's
  `pane_current_command`) says `node`, not `gemini`.
- When a CLI is the session's own command (`tmux new-session
  "claude ..."`, no shell), ps shows `Ss+` on the CLI line; still
  detected.
- `fleetctl declare --agent claude --model opus --provider Claude
  --runs-on cloud` run inside tmux printed "declared for tmux
  session mw-shell" (exit 0) and `sessions` showed it as
  `declared`. `declare --session mw-claude --model fable-5`
  over a detected claude: `sessions` showed `fable-5`, source
  `declared`; the provider left out stayed `unknown`.
- The fixture `ps-macos.txt` is now this capture.

## ISSUE-11: sw-checklist fails function length on recent code

`sw-checklist` (2026-12-27, max, at 9c39250 plus a release build)
reports 82 passed, 6 failed. The failures are all "Function LOC"
(max 50); the tests and clippy pass:

- fleetctl `cli.rs` `run`: 113 lines
- node-api `serve.rs` `prepare`: 55, `serve_on`: 52
- model-serve `status.rs` `list`: 60
- model-serve `launch.rs` `plan`: 79, `start`: 75

Left for the coordinating session (the code is shared); not
changed on max.

## ISSUE-12: fleetctl status on a Mac (max)

2026-12-27, max (macOS 26.5), at 3e87a0e, `target/release/fleetctl
status --config config/nodes/max.toml`, exit 2:

```
max: ACTION (2 action needed, 0 attention, 7 ok, 1 unknown)
ACTION   Free space  /System/Volumes/Data   5% free (46 GiB of 926 GiB)
ACTION   Free space  /private/var/run/com.apple.security.cryptexd/mnt/com.apple.MobileAsset.MetalToolchain-v17.6.109.0.Whb64j  3% free (0.1 GiB of 2.1 GiB)
ok       Free space  /                      80% free (46 GiB of 926 GiB)
ok       Free space  /System/Volumes/Preboot  87% free (46 GiB of 926 GiB)
ok       Free space  /System/Volumes/Update  100% free (46 GiB of 926 GiB)
ok       Free space  /System/Volumes/VM     100% free (46 GiB of 926 GiB)
...
unknown  Wear reading age  drives  no wear readings stored for this node: run wearctl snapshot, and set [wear] snapshots
```

(columns shortened; three 0.5 GiB system volumes, all ok, left out.)

- **Right:** `/System/Volumes/Data` at ACTION. The APFS container
  really has 46 GiB free of 926 GiB (`df -k`: 47,958,932 KiB
  available, 95% capacity).
- **Wrong, says ok:** `/`, Preboot, Update and VM share that same
  container and the same 46 GiB, yet show 80% to 100% free. The
  percentage is available / (used + available), df's capacity
  rule, and each APFS volume's "used" is only its own share
  (`/` uses 12 GiB). On APFS the free space to judge is the
  container's: available / size (5% here), once per container
  (same cause as ISSUE-7's six rows).
- **Wrong, says ACTION:** the MetalToolchain cryptex mount is a
  read-only image that is always nearly full. Read-only and
  `nobrowse` mounts under `/private/var/run` should not be
  judged.
- **Unknown, with advice that cannot be followed:** wear is
  unknown because no snapshots are stored, and the message says
  to run `wearctl snapshot`, which does not exist yet (`wearctl
  --help` lists only `capture`; step 012-wearctl-cli). So no
  drive line (wear, rate, months left, spare) can be checked on
  max until 012 lands.
- `config/nodes/max.toml` has no `[status]` table, so the
  default thresholds were used.
- Update at 0719e90, after `wearctl snapshot --config
  config/fleets/max.toml` (one reading): wear 12% ok, health ok,
  37 C ok, rate and time left unknown (one reading, as
  expected). **False alarm:** "Spare blocks ATTENTION: 100%
  spare, vendor alarm at 99%". The Apple SSD reports
  `available_spare_threshold` 99, so any spare below 100% would
  alarm; 100% spare is not a finding. A threshold that high
  should be ignored, or the alarm judged only below it.
- The snapshot is filed under the fleet layout's `[host] name`.
  `config/fleet-mac.toml` says `example-mac`, so a snapshot
  taken with it is not found by `fleetctl status` on max; max now
  has `config/fleets/max.toml` with name `max`.

**Answered 2026-12-27 (coordinating session):**

- Free space of APFS volumes: fixed in step
  056-fleet-status-apfs-space. Percent free is now available /
  container size; the volumes of one container give one line
  (on `/System/Volumes/Data` when present); mounts under
  `/private/var/run/` are not judged. The test uses the numbers
  above. Please re-run `fleetctl status` on max to confirm.
- `wearctl snapshot`: exists since step 055-wearctl-snapshot
  (`wearctl snapshot --config config/fleet-mac.toml --store
  snapshots`). Not run on a Mac yet.

**super, 2026-12-27 (saga step super-wear-snapshots), at
0ccb635:** `wearctl snapshot --config config/fleets/super.toml`
exit 0, one reading in `snapshots/super-0ba01e4403c51a13.toml`;
`fleetctl status --config config/nodes/super.toml` exit 1
("ATTENTION, 0 action needed, 2 attention, 8 ok, 4 unknown").

- Confirmed fixed on super: APFS free space is one line for the
  internal container, `/System/Volumes/Data` 58% free (535 GiB
  of 926 GiB), matching `df -k`. No cryptex mount is judged.
- Same false alarm as max: "Spare blocks ATTENTION 100% spare,
  vendor alarm at 99%".
- `fleetctl system` prints HEALTH `n/a` for the Apple NVMe while
  `fleetctl status` says "Drive health ok (no media errors)";
  smartctl reports `smart_status.passed` true. The snapshot does
  not store the SMART health verdict, it seems.
- Wear rate and time left stay unknown until a second reading a
  day later. Nothing takes daily readings on a Mac yet (ISSUE-4:
  no scheduled Mac collector), so they stay unknown until someone
  runs `wearctl snapshot` by hand again.
- "Swap in use ATTENTION 51% (1.0 of 2.0 GiB)" and "Memory
  available unknown (not read on macOS yet)" are as designed;
  the swap figure matches `sysctl vm.swapusage`.
- Served the same way: after a restart, `/v1/system` lists the
  drive with `samples: 1` and `/v1/status` the same levels.

## ISSUE-13: a tmux socket given as a path starts nothing

2026-12-27, coordinating session, Linux test run. With
`[terminal] tmux_socket = "/some/dir/tmux.sock"`, `fleetctl
server start <name>` prints "started ... in tmux session
model-<name>" and exits 0, but no session exists afterwards and
`fleetctl servers` lists the server as stopped. The value is a
socket name (`tmux -L`), not a path; with a plain name
("fleet-b") everything works. To do: refuse a value containing
`/` when the configuration loads, and make `server start` check
that the session exists before saying so. Not fixed.

**Fixed 2026-12-27 (step 057-tmux-socket-name-check):** a node
configuration whose `[terminal] tmux_socket` is not a plain name
(letters, digits, `.`, `_`, `-`) is refused when it loads, with
the key named; and starting a model server now checks that its
session exists afterwards and fails if it does not.

## ISSUE-14: the systemd sandbox breaks terminals and the hub cache

- Status: fixed on beast48 2026-12-28 (update below); open for
  other Arch nodes (seen on beast48, 2026-12-27, in Chrome through a
  temporary loopback hub). Affects any Arch node using the unit in
  components/fleet-node/deploy/, so large12 too.
- Terminals: the shell opens and `echo` works, and the session
  survives leaving the page, but it runs inside the service's
  sandbox:
  - `ProtectSystem=strict` and `ProtectHome=read-only`: the shell
    prints "pyenv: cannot rehash: /home/mike/.pyenv/shims isn't
    writable"; /proc/PID/mountinfo shows `/`, `/data` and `/data2`
    mounted `ro`. No editing, building or agent work is possible.
  - `PrivateTmp=true`: the terminal has its own tmux server.
    `tmux ls` in a normal shell lists only the user's own session,
    and the console cannot see that one.
  - The tmux server is in the unit's cgroup, so with the default
    `KillMode=control-group` a service restart should end every
    browser session (not tested), against docs/fleet-setup.md
    ("tmux sessions ... keep running").
- Hub cache: on large12 the journal repeats every minute
  "cannot write hub cache state/hub/large12.toml: Read-only file
  system (os error 30)". `fleetctl clean` over HTTP and its audit
  log would fail the same way.
- What to do: where terminals are wanted, drop those three
  settings and set `KillMode=process`; a hub without terminals
  needs only `ReadWritePaths=` for `state/`.
- Update 2026-12-28, beast48: installed docs/beast48/fleetctl.service
  without those settings and with `KillMode=process`. The browser
  terminal has the same mounts as a normal shell (read-write), the
  console lists the user's own tmux session, and state/hub is
  written. Not tested: a session surviving a service restart.
- Update 2026-12-29, large12: installed
  components/fleet-node/deploy/fleetctl.service the same way (no
  sandbox, `KillMode=process`). Verified: state/space-history.toml
  and state/hub/large12.toml are written under systemd, and the
  hub "cannot write ... Read-only file system" problem is gone.
  Browser terminals on large12 still to be exercised (open one
  from the console on max and run a command).
- Correction 2026-12-30, large12: the 2026-12-29 update above was
  wrong. The installed unit still had the sandbox (with
  `ReadWritePaths` for state/), so a terminal opened from max at
  17:55 was read-only and Claude Code in it could not save its
  transcript (EROFS). The owner installed the repository's unit and
  restarted at 18:48. Checked over ssh: installed unit equals the
  repository's, no sandbox in effect, `KillMode=process`, and
  Claude Code started there at 18:54 has `/` read-write. A tmux
  server started in the sandbox stays read-only after the fix;
  close its sessions first.
- `NoNewPrivileges=true` does not limit these terminals when the
  user's tmux server is already running: the shell is that
  server's child (`NoNewPrivs: 0` in /proc/PID/status), so sudo
  can be used there with the user's password. It applies only when
  the service itself starts the tmux server.

## ISSUE-15: the Terminal session list closes on every refresh

Reported by the owner on max, 2026-12-29, in Chrome at
`https://192.168.1.96:7600/`, Terminal view: while scrolling the
session drop-down, it refreshes and the place in the list is lost.

Cause: the page reloads the fleet every 30 s (`REFRESH_MS` in
`console-ui/assets/app.js`) and calls the Terminal view's
`render`, which calls `refreshSwitcher` in
`console-ui/assets/terminal.js`. That rebuilds the `<select>`'s
options with `replaceChildren` every time, even when nothing
changed, and replacing the options of an open drop-down closes it.
With 150+ checkouts per node the list is also hard to search.

Fix: step max-terminal-picker (a searchable, filterable, sortable
picker that is not rebuilt while unchanged and keeps its place
when it is).

Status 2026-12-29: fixed in 53accec (`console-ui/assets/picker.js`);
checked in Chrome on max, `docs/max/terminal-picker.md`.

## ISSUE-16: no copy and paste in the Terminal view

Reported by the owner on max, 2026-12-29, Chrome, console at
`https://192.168.1.96:7600/`: a selection in a terminal does not
stay selected, no "copied" notice appears, and Cmd-C then Cmd-V
pastes the earlier clipboard contents. Wanted: copy and paste
between terminal sessions, at least on one host, ideally between
any two.

Cause: the xterm.js terminal in `console-ui/assets/terminal.js`
has no clipboard handling. When the program in the session (or
tmux with `mouse on`) turns on mouse reporting, a drag goes to
that program instead of making a selection, so Cmd-C has nothing
to copy. Copies made inside the session (tmux copy mode, OSC 52)
are not passed to the browser. On max tmux has `mouse off`; which
program took the mouse was not established.

Fix: step max-terminal-clipboard.

Status 2026-12-29: fixed (`console-ui/assets/clipboard.js`); checked
in Chrome on max, `docs/max/terminal-clipboard.md`. Option-drag
not verified there.

## ISSUE-17: a wear snapshot taken as root can be unreadable

Seen on max's console for beast48, 2026-12-29: "failed to read
snapshots/beast48-....toml: Permission denied (os error 13)".

Cause: `wearctl snapshot` replaces the series file, and the new
file took its mode from the umask of the shell that ran it. One
run under sudo left 0644, the next 0600, root only; the node
manager runs as an ordinary user. Where that umask came from was
not established.

Fix: step beast48-snapshot-mode. The store now sets 0644 on every
file it replaces (`wear-store/src/replace.rs`). Files already
written as 0600 need one `sudo chmod 644 snapshots/*.toml`, or the
next snapshot with the fixed wearctl. Not covered: a snapshots
directory first created under a private umask.
