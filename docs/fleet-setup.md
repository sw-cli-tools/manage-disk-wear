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
