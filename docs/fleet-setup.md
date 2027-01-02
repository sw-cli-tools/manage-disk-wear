# Fleet console: setup and manual test

How to start the node managers, check each one, and open the
console in a browser. Work through the stages in order; each one
ends with a check. Commands run from the repository root on the
machine named. `docs/features.md` describes the design;
`docs/plan.md` says what is built.

Terms: every machine runs one **node manager** (`fleetctl
serve`). One of them is also the **hub**: it pulls the others and
serves the web pages. The browser only ever talks to the hub.

## Stage 0: build (every machine)

```bash
git pull
(cd components/fleet-node && cargo build --release)
```

The binary is `target/release/fleetctl`. Each machine has its own
configuration file, `config/nodes/<name>.toml` (copy
`config/node.toml` if yours does not exist; set `[node] name` and
`[scan] roots`).

Check, on each machine:

```bash
target/release/fleetctl projects --config config/nodes/<name>.toml --sort build
target/release/fleetctl system --config config/nodes/<name>.toml
```

Both print a table. `system` lists drive wear only if `wearctl`
has stored snapshots on that machine.

## Stage 1: one machine, loopback only

No token and no network exposure: the node manager listens on
127.0.0.1 and is its own hub. Add to that machine's file:

```toml
[hub]
enabled = true

[[hub.nodes]]
name = "<name>"
url = "http://127.0.0.1:7600"
```

Start it (Ctrl-C stops it):

```bash
target/release/fleetctl serve --config config/nodes/<name>.toml
```

Check from a second terminal on the same machine:

```bash
curl -s http://127.0.0.1:7600/v1/health
curl -s http://127.0.0.1:7600/api/fleet
```

Then open `http://127.0.0.1:7600/` in a browser on that machine.
Projects lists the checkouts; Systems shows one card. The first
scan can take a while on a machine with many checkouts; until it
ends the data routes answer 503 and the hub shows the node as
offline.

## Stage 2: every machine on the LAN

A node manager refuses to listen beyond loopback without a token.
On each machine, make a token (any long random text, 16
characters or more) in a file only you can read, outside the
repository:

```bash
mkdir -p ~/.config/fleetctl
openssl rand -hex 32 > ~/.config/fleetctl/token
chmod 600 ~/.config/fleetctl/token
```

Point the machine's file at it and bind its LAN address (or
`0.0.0.0` for every interface):

```toml
[serve]
bind = "0.0.0.0:7600"
token_file = "/home/<you>/.config/fleetctl/token"
```

Start `fleetctl serve` on each machine as in stage 1.

Check, from any other machine, with that node's token:

```bash
curl -s -H "Authorization: Bearer <token>" http://<node>:7600/v1/health
curl -s http://<node>:7600/v1/health        # must answer 401
```

## Stage 3: the hub

Pick one always-on machine (large12). The hub needs each node's
token in a file of its own, and its own entry too:

```toml
[hub]
enabled = true

[[hub.nodes]]
name = "large12"
url = "http://127.0.0.1:7600"
token_file = "/home/<you>/.config/fleetctl/token"

[[hub.nodes]]
name = "max"
url = "http://max.local:7600"
token_file = "/home/<you>/.config/fleetctl/max.token"
```

Restart `fleetctl serve` on the hub. Open `http://large12:7600/`
from any machine on the LAN; the page asks once per tab for the
hub's token (the one in the hub's own `[serve] token_file`).

Check: Systems shows one card per node. Stop the node manager on
one machine; within a minute its card turns to "offline, last
seen ..." and keeps its data. Start it again and it comes back.

## Stage 4: terminals

On each machine that should offer terminals:

```toml
[terminal]
enabled = true
```

Restart that node manager. In the console, a Projects row's
Terminal link opens a tmux session in that checkout on that
machine. Check: type a command, close the tab, open the same
link again; the session is still there. A machine without tmux
gives a plain shell and says so.

Until stage 5 is done, keystrokes and tokens cross the LAN in
clear text. `fleetctl serve` prints a warning at start when
terminals are enabled without TLS on a non-loopback address.

## Stage 5: TLS

Create the fleet's private CA once, on one machine (the hub),
then one certificate per node. `--host` names every DNS name or
IP address the node is reached by; the node name and loopback
are always included.

```bash
target/release/fleetctl tls ca --out ~/.config/fleetctl/ca
target/release/fleetctl tls cert --ca ~/.config/fleetctl/ca --name max --host max.local --out /tmp/certs
```

Move `max.crt` and `max.key` to max (`scp`), keep the key
readable only by you, and delete the copies. The CA key
(`fleet-ca.key`) never leaves the machine it was made on. On
each node:

```toml
[serve]
tls_cert = "/home/<you>/.config/fleetctl/max.crt"
tls_key = "/home/<you>/.config/fleetctl/max.key"
```

On the hub, change every node URL to `https://` (using a name
the node's certificate was issued for) and name the CA:

```toml
[hub]
ca_file = "/home/<you>/.config/fleetctl/ca/fleet-ca.crt"
```

Restart everything. Check from another machine that has a copy
of `fleet-ca.crt`:

```bash
curl -s --cacert fleet-ca.crt -H "Authorization: Bearer <token>" https://<node>:7600/v1/health
curl -s https://<node>:7600/v1/health       # must fail: unknown issuer
```

The browser warns about the hub's certificate until
`fleet-ca.crt` is imported as a trusted authority (macOS:
Keychain Access, then set "Always Trust"; Firefox: Settings,
Certificates, Authorities; Chrome on Linux: Settings, Manage
certificates, Authorities). Certificates last 820 days; issue a
new one with a new `--out` directory before then.

## Every machine a hub

Any node manager can also be a hub, so the console can be opened
on whichever machine is up. A hub only reads the others; hubs do
not talk to each other and keep no shared state, so several at
once is safe. The procedure, on each of the four machines:

1. Finish stage 2 on all four first: each has a token file, binds
   its LAN address, and answers the stage 2 `curl` check from
   another machine.
2. Give this machine the other three tokens, one file each,
   readable only by you, outside the repository. From the
   machine that owns the token:

   ```bash
   scp ~/.config/fleetctl/token <this-machine>:.config/fleetctl/<owner>.token
   ```

   Twelve copies in all (four machines, three tokens each).
3. In this machine's `config/nodes/<name>.toml`, enable the hub
   and list all four nodes, itself by loopback or LAN address:

   ```toml
   [hub]
   enabled = true

   [[hub.nodes]]
   name = "large12"
   url = "http://large12:7600"
   token_file = "/home/<you>/.config/fleetctl/large12.token"

   [[hub.nodes]]
   name = "beast48"
   url = "http://beast48:7600"
   token_file = "/home/<you>/.config/fleetctl/beast48.token"

   [[hub.nodes]]
   name = "max"
   url = "http://max.local:7600"
   token_file = "/home/<you>/.config/fleetctl/max.token"

   [[hub.nodes]]
   name = "super"
   url = "http://super.local:7600"
   token_file = "/home/<you>/.config/fleetctl/super.token"
   ```

   For its own entry a machine names its own token file. Use the
   host names or addresses that resolve on your LAN.
4. Restart `fleetctl serve` on this machine. Its start line now
   ends "and the fleet console at http://...".
5. Check from the command line, with this machine's own token:

   ```bash
   curl -s -H "Authorization: Bearer $(cat ~/.config/fleetctl/token)" http://127.0.0.1:7600/api/fleet
   ```

   Every node should have `"online":true`; a node that does not
   carries an `"error"` saying why (wrong token: HTTP 401; not
   running or firewalled: connection refused or timed out).
6. Check in a browser on another machine:
   `http://<this-machine>:7600/`, token of this machine. Systems
   shows four cards, all online; Projects lists checkouts from
   all four (filter by node to see each).
7. Stop the node manager on one other machine: within a minute
   its card here says offline and keeps its data. Start it again.

With TLS (stage 5), step 2 also copies `fleet-ca.crt` to every
machine, each `[hub]` names it as `ca_file`, and the URLs become
`https://`. The browser then needs a certificate for whichever
hub it opens, which every node already has.

## Cleaning build output from the console

Every Projects row with build output has a "Clean" action. It
opens a dialog with four levels, smallest loss first, and shows
a dry run for the chosen level: each path and what it frees.
Nothing is deleted by looking.

To delete from the console, the node that owns the checkout must
allow it in its configuration, then be restarted:

```toml
[clean]
remote = true
```

Then type the checkout's directory name in the dialog and press
Delete. Check: at "Keep binaries" the program in `target/debug`
still runs afterward; the node's deletion log
(`[clean] audit_log`, default `state/clean-audit.toml`) has one
entry per removed path; the Build column shrinks after the next
refresh. While a `cargo build` runs in the checkout the dialog
says "Blocked" and Delete stays off.

On a node without `remote = true` the dialog still shows the dry
run and says how to delete: the setting, or on the node itself

```bash
target/release/fleetctl clean <checkout> --level keep-binaries --config config/nodes/<name>.toml --confirm <directory-name>
```

Start with "Incremental only" or "Keep binaries" on a checkout
you can rebuild; the keep-binaries level has not been run on a
Mac yet.

## Models and GPUs

Each machine says where it keeps downloaded models in its own
models configuration. Copy the example and edit the roots:

```bash
mkdir -p config/models
```

```bash
cp config/models.toml config/models/<host>.toml
```

Then name it in `config/nodes/<host>.toml` and restart the node
manager:

```toml
[models]
config = "config/models/<host>.toml"
```

Check on the machine itself:

```bash
target/release/fleetctl models --config config/nodes/<host>.toml
```

```bash
target/release/fleetctl gpu --config config/nodes/<host>.toml
```

`models` lists every model under the roots, largest first. A
model's kind is only what the configuration declares (per root,
or by a `[[rules]]` entry matching its path); the rest is shown
as `unknown`. `gpu` reads `nvidia-smi` on Linux. On a Mac it
reads `macmon` (no root needed; `brew install macmon`), looked
for in `/opt/homebrew/bin`, then `/usr/local/bin`, then `PATH`:
GPU busy, power and temperature, and the processes that used the
GPU during its one-second sample, with their share (from the GPU
time `ioreg` keeps per process). The GPU shares the Mac's memory:
"Memory" is what is allocated to the GPU (from `ioreg`) of the most
Metal recommends it use (`recommendedMaxWorkingSetSize`, a share
of RAM: 51.8 GiB of 64 GiB on max). A loaded model that is not
generating uses no GPU time, so it is not listed, but its memory
is in the GPU's figure.

In the console, the Models view shows the GPUs of every node
(refreshed every five seconds while the view is open) and one
table of all models, with search, node and kind filters, and
sorting. A node keeps its inventory for five minutes; "Rescan
models" reads the directories again.

Not recognized yet: Ollama's blob store, and bare `.bin` files.
If a model you expect is missing, note its path and layout in
`docs/<host>/`.

## Model servers

Define the servers a machine can run in its models
configuration, as a program and an argument array (see the
commented example at the end of `config/models.toml`):

```toml
[[servers]]
name = "qwen4"
program = "/usr/bin/llama-server"
args = ["-m", "/disk2/models/llm/qwen4-coder-q5.gguf", "--port", "8081"]
port = 8081
health_url = "http://127.0.0.1:8081/health"
```

On the machine:

```bash
target/release/fleetctl servers --config config/nodes/<host>.toml
```

```bash
target/release/fleetctl server start qwen4 --config config/nodes/<host>.toml
```

```bash
target/release/fleetctl server stop qwen4 --config config/nodes/<host>.toml
```

A started server runs in the tmux session `model-qwen4` and
keeps running when the node manager stops. If it shows
`failing`, its console has the program's output: in the console
use the Console link, on the machine `tmux attach -t
model-qwen4` (add `-L <socket>` if `[terminal] tmux_socket` is
set).

The Models view lists every node's servers. To start and stop
them from the console, the node must allow it in its models
configuration, then be restarted:

```toml
[control]
remote = true
```

A session shows under a server's "Used by" when its declared
model is the server's name, for example

```bash
target/release/fleetctl declare --config config/nodes/<host>.toml --agent opencode --model qwen4 --runs-on <host>
```

## Status: what needs attention

`fleetctl status` judges this machine's drives and file systems:

```bash
target/release/fleetctl status --config config/nodes/<host>.toml
```

For each drive it shows wear used, wear rate per month, months
left at that rate, spare blocks, health and the age of the
reading; for each file system the free space. Each line starts
with `ok`, `ATTENTION`, `ACTION` or `unknown` (with the reason).
The exit status is 0, 1 (something needs attention), 2
(something needs action) or 3 (configuration did not load), so
it can be run from a timer.

Wear readings come from the snapshot store, which `wearctl
snapshot` appends to (one reading per drive per run):

```bash
sudo target/release/wearctl snapshot --config config/fleet.toml --store snapshots
```

Give each drive its manufacture date in that fleet layout, from
its label or purchase record, so its age can be judged (a drive
past its estimated service life is flagged even with no errors;
a hard disk at 10 years, an SSD at 12):

```toml
[[devices]]
path = "/dev/sda"
manufactured = "2015-03"
```

A drive that gives no S.M.A.R.T. reading at all (some USB
enclosures) is still recorded when it has that date.

Use the fleet layout this machine already uses for `wearctl
capture`, and the directory its node configuration names under
`[wear] snapshots`. Run it once a day (a systemd timer or
launchd job; nothing in this repository installs one yet). The
wear rate needs two readings at least a day apart within the
last 30 days; until then it shows as unknown, with that reason.

The limits are in `config/status.toml`, which shows the built-in
defaults. To change them on a machine, copy the file, edit it,
and name the copy in the node configuration:

```toml
[status]
thresholds = "config/status.toml"
```

Stricter limits for one machine or one drive, or leaving a mount
point out, go in `[[drive]]` and `[[filesystem]]` entries; the
examples are at the end of the file. The node manager serves the
same judgment at `GET /v1/status` and refuses to start on a
thresholds file with a mistake, naming the line.

### The Status page

A hub's console opens a Status view (first in the navigation):
the whole fleet on one page, one card per machine, the worst
first. It shows what `fleetctl status` shows for each machine,
plus build output per file system and whether the hub reaches
the machine. Lines that need action or attention say what to do
and link to where to do it.

A machine that is off shows as "offline, last seen ..." (yellow
after 10 minutes, red after a day) with its last known levels
below, set apart. For a laptop that is often away, name it in
the hub's thresholds file so it is shown as unknown instead:

```toml
[reachability]
expected_offline = ["max"]
```

The tabs above the cards open one machine at a time
(`#/status?node=<name>`): every indicator of that machine in one
table, with the limits each was judged by and when it was
measured. Besides drives and space it lists memory, swap (green
when none is used, yellow up to half, red above half: swap writes
to the drive), load per CPU, each GPU's free memory and temperature, model servers
that are failing, and the days left on the TLS certificate.

The Name column, and the Label column of the Systems view and
of `fleetctl system`, show what you named a drive or file
system; `*no-label*` means it has no name. On Linux the name
is the file system label (`e2label /dev/sdb1 backup-2019`,
`mkfs.ext4 -L`, `btrfs filesystem label`), and a drive shows
the labels of the file systems on it, including ones inside
LUKS or LVM. On a Mac it is the volume name (`diskutil info
<mount point>`); a drive shows the names of its mounted
volumes: a USB drive by its own, the internal drive by
"Macintosh HD" (or whatever you renamed it). The system's own
volumes under `/System/Volumes/` (Data, VM, Preboot, Update)
keep their names on their file system rows but are left out
of the drive's.

The Trend column draws the stored history behind a line: wear
and terabytes written from the wear snapshots, free space from
a history the node manager keeps by itself in
`state/space-history.toml` (one reading per file system per
hour at most, 90 days). A free-space trend appears once two
days have a reading, so the day after a machine is updated.

Every machine needs the current build for its card to fill in:
a node manager from before this step answers the hub but serves
no status, and its card says so.

## Launching an agent session

Name the agent CLIs a machine has, and the models they can use,
in its models configuration (the commented example is at the end
of `config/models.toml`):

```toml
[[agents]]
name = "opencode"
program = "opencode"
args = ["--model", "{model}"]

[[endpoints]]
name = "qwen4"
provider = "llama.cpp"
runs_on = "beast48"
url = "http://beast48:8081/v1"
agents = ["opencode"]
```

The node needs `[terminal] enabled = true`; restart its node
manager after editing. Then, in the console's Projects view,
"Launch" on a row opens a dialog: choose the agent and the
model, check the command shown, press Launch. The agent starts
in that checkout in a tmux session named `<directory>-<agent>`
and its terminal opens. The Projects row then shows the agent
and model as declared.

If the dialog reports that the program "ended at once", the CLI
is not on the PATH of that node's tmux server: give `program` as
a full path.

## Who works where: agents and models

The Projects view has an "Agent / model" column: for every
checkout, the tmux sessions working in it and the agent CLI and
model of each. A value is either declared or detected:

- **Detected**: the agent CLI running in the foreground of the
  session's active pane (`claude`, `codex`, `antigravity`,
  `opencode`, `gemini`, `aider`) and the `--model` or `-m` on its
  command line. A model chosen inside the CLI or in its own
  configuration is not seen and shows as "unknown model".
- **Declared**: set by hand, in the Terminal view ("Declare
  agent") or on the node:

  ```bash
  target/release/fleetctl declare --config config/nodes/<name>.toml --agent claude --model <model> --provider Claude --runs-on cloud
  target/release/fleetctl sessions --config config/nodes/<name>.toml
  ```

  Run inside a tmux session, `declare` applies to that session;
  elsewhere, add `--session NAME`. A declaration replaces the
  previous one whole and ends with the tmux session.

Declared values win over detected ones. Only tmux sessions are
cataloged: an agent started outside tmux is not seen. The hub
picks sessions up with its regular pull, so the column can lag
by `[hub] poll_secs`.

## Updating a machine

Whenever the branch has new commits you want (new indicators, a
fix), on each machine:

```bash
git pull --ff-only
```

```bash
(cd components/fleet-node && cargo build --release)
```

```bash
(cd components/wear-telemetry && cargo build --release)
```

Then stop `fleetctl serve` on that machine (Ctrl-C where it
runs) and start it again with the same command. Building while
it runs is safe: the running program keeps the old binary until
it is restarted. A restart drops open browser terminals, which
reconnect; tmux sessions, agents and model servers keep running.

The order of machines does not matter. Old and new node managers
work together: a hub shows what each node serves, so a node not
yet updated simply lacks the newer lines. Update the hub you
browse first if you want the new pages at once, then the others
when convenient. Changes to `config/nodes/<host>.toml`, the
models file or the thresholds file also need only the restart,
not a build. `wearctl snapshot` and `fleetctl status` are run
fresh each time, so they pick up a new build by themselves.

### From the console: the Update button

With an `[update]` section in the node's configuration (paths of
the checkout, `cargo` and the install directory beside
`current`, and `remote = true`), Systems shows an Update button
on that node, and `fleetctl update --config config/nodes/<host>.toml`
does the same on the machine:

```toml
[update]
repo = "/data2/github/sw-cli-tools/manage-disk-wear"
cargo = "/home/mike/.cargo/bin/cargo"
install = "/home/mike/.local/fleetctl"
remote = true
```

It refuses when tracked files have uncommitted changes or the
pull is not a fast-forward, so commit the section before
restarting to read it. A failed build keeps the running one.
When no commit since the running build touches `components/` or
`.cargo/` (another node's config, docs, step records), it pulls
and stops: nothing to build, no restart. After a build it stages
the new fleetctl, swaps `current` and exits with status 75; the
service manager (launchd `KeepAlive`, systemd
`Restart=on-failure`) starts the new build.

### Compatibility number

Each node reports its build (`0.1.0-<commit>`) and the
compatibility number of its code
(`components/fleet-update/crates/self-update/src/version.rs`,
`COMPAT`). The Status page judges by the number alone: equal is
green, and the text still names both commits and which is newer;
a node whose number is lower (or not reported) is red, "node
update needed"; higher is red, "hub update needed".

Bump `COMPAT` by one, in the same commit, only when every node
must catch up: a route or a field that the hub or another node now
depends on, or a changed meaning of one. Do not bump it for
anything a node can run without: new lines in a page, fixes, a
new indicator, config, docs. When unsure, do not bump: an old
node then shows fewer lines, which is how old and new node
managers already work together.

### On a Mac: keep the Local Network permission

macOS asks before a program may reach other machines on the LAN
(System Settings, Privacy & Security, Local Network), and a cargo
build is ad-hoc signed, so every rebuilt `fleetctl` is a new
program to macOS: after an update the hub reports "No route to
host" for every other node until the new build is allowed
(`docs/issues.md` ISSUE-9). To allow it only once, let launchd
start `fleet-launch` instead, which is built once and never
rebuilt in place, and which runs `fleetctl` as its child:

```bash
(cd components/fleet-launch && cargo build --release)
```

```bash
mkdir -p ~/fleetctl/launcher && cp target/release/fleet-launch ~/fleetctl/launcher/
```

In the launchd agent, put `/Users/<you>/fleetctl/launcher/fleet-launch`
first in `ProgramArguments`, before the `fleetctl` path, and keep
`fleetctl` behind a symlink that each update moves
(`docs/max/local.fleetctl.plist` is the example). Reload the agent
with `launchctl bootout gui/$(id -u)/local.fleetctl`, then
`launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.fleetctl.plist`.
Each update then puts the new `fleetctl` in a new versioned
directory, moves the symlink, and restarts the agent with
`launchctl kickstart -k gui/$(id -u)/local.fleetctl`. Allow
`fleet-launch` once if macOS asks. Do not copy a newer
`fleet-launch` over the installed one: that is a new program
again.

## Running as a service

`components/fleet-node/deploy/` has an example systemd unit and
an example launchd agent. They have not been installed on a real
node yet.

## What has and has not been checked

Checked in this repository's tests and in a headless Chromium on
one Linux machine, with several node managers on loopback ports:
every stage above, including TLS end to end. Not yet checked:
any of it on macOS, across real machines, in Safari or Firefox,
or as a service. Record what you find per node in the saga (see
"Per-node work" in `docs/plan.md`).
