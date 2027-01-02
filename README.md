

## Fleet console (in progress)

### The console, view by view

One hub (here max) serves the console for the whole fleet at
`https://<hub>:7600`. Each view:

**Status**: what needs attention on each node, worst first (drive
wear, free space, build output, reachability, build compatibility),
each with what to do about it.

![Status view](docs/images/console-status.jpg)

**Projects**: every checkout on every node, with its size, build
output, git state, saga step and agent; searchable and filterable,
with a count per host, and links to open a terminal, launch an
agent or clean build output there.

![Projects view](docs/images/console-projects.jpg)

**Systems**: each node's hardware, file systems and drive wear,
the build it runs, and an Update button that pulls, builds and
restarts it.

![Systems view](docs/images/console-systems.jpg)

**Models**: each node's GPUs (busy, memory, the processes using
them), its model servers, and the models downloaded on it.

![Models view](docs/images/console-models.jpg)

**Terminal**: a tmux session on any node in the browser, chosen
from a picker that lists the most recently used sessions first.

![Terminal view](docs/images/console-terminal.jpg)

A web front-end for managing projects across the fleet is being
built on top of the wear tools; see `docs/features.md`. The first
part, the per-node `fleetctl`, works on Linux:

```bash
(cd components/fleet-node && cargo build --release)
target/release/fleetctl projects --config config/node.toml   # checkouts, sagas, sizes
target/release/fleetctl system --config config/node.toml     # file systems, drive wear
target/release/fleetctl serve --config config/node.toml      # read-only JSON API
target/release/fleetctl clean <checkout> --level keep-binaries --config config/node.toml   # dry run
```

To see the whole fleet in a browser, pick one node as the hub: in
its `config/node.toml` set `[hub] enabled = true` and list every
node manager under `[[hub.nodes]]` (the example file shows the
shape). Run `fleetctl serve` there and open its address. Nodes
listen on loopback unless `[serve] token_file` is set; with a
token set, the page asks for it once per browser tab.

Terminals are off until a node's `config/node.toml` has
`[terminal] enabled = true`. Then the Terminal view (and the
Terminal link on each Projects row) opens a tmux session on that
node; the session keeps running when the tab closes. A terminal
is a shell as the user running `fleetctl serve`, and traffic is
not encrypted unless TLS is set up (`fleetctl tls`).

The console's Projects view can run the same cleanup (dry run
first, typed confirmation) on nodes that set `[clean] remote =
true`.

`fleetctl models` lists the models downloaded on a node (size,
format, declared kind, date, path) and `fleetctl gpu` its NVIDIA
GPUs; the console's Models view shows both for the whole fleet.
Model directories are named per node in a models configuration
(`config/models.toml` is the example).

`fleetctl servers` and `fleetctl server start|stop <name>` run the
model servers a node defines (`[[servers]]` in its models
configuration: a program and an argument array), each in its own
tmux session; the Models view shows their state and can start and
stop them on nodes that set `[control] remote = true`.

`fleetctl status` says what needs attention on this machine:
drive wear used, wear rate per month, time left, and free space
per file system, each `ok`, `ATTENTION` or `ACTION` by the
limits in `config/status.toml`.

The console's Status view shows that judgment for the whole
fleet on one page, worst machine first, with what to do about
each line that is not OK.

The Projects view can launch an agent session in a checkout:
choose an agent CLI and a model endpoint the node defines
(`[[agents]]`, `[[endpoints]]` in its models configuration) and
it starts in a new tmux session with its declaration recorded.

`fleetctl sessions` lists this node's tmux sessions with the agent
CLI and model of each (detected from the running process, or
declared with `fleetctl declare`); the console shows the same per
checkout across the fleet.

`docs/fleet-setup.md` walks through starting the node managers,
the hub, terminals, and TLS, with a check after each stage.


Edit `config/node.toml` first: the node's name and the
directories that hold its project checkouts.
