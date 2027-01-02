# manage-disk-wear

<img src="components/fleet-console/crates/console-ui/assets/favicon.svg" alt="" width="48" height="48">

Rust tools that watch SSD wear across a small mixed fleet (two Apple
silicon Macs whose SSDs cannot easily be replaced, two Arch Linux
workstations whose drives can), and a web console that shows where the
write-heavy work is, so it can be moved off the Macs.

## The console, view by view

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

## Summary

- `wearctl` reads each drive's SMART data through `smartctl -j`,
  keeps an append-only TOML history per drive, and forecasts when
  each wear threshold is reached.
- `fleetctl` runs on every node: it scans project checkouts (git
  state, saga step, build output), reports file systems, drives,
  GPUs and models, serves all of it over HTTPS, and can clean
  build output, run tmux terminals and model servers, and update
  itself.
- One node runs as the hub and serves the fleet console above: a
  Status page of what needs attention, and Projects, Systems,
  Models and Terminal views over every node.

## Status

In daily use on the four machines of the fleet (beast48, large12,
max, super), under active development. Saga roadmap:
[docs/plan.md](docs/plan.md); features and decisions:
[docs/features.md](docs/features.md); known problems:
[docs/issues.md](docs/issues.md); what changed:
[CHANGES.md](CHANGES.md).

## Build

Each directory under `components/` is its own Cargo workspace;
all of them share the repository's `target/`. Rust stable,
`smartctl` (smartmontools) and `tmux` are needed; on Macs also
`macmon` for GPU readings.

```bash
(cd components/fleet-node && cargo build --release)       # fleetctl
(cd components/wear-telemetry && cargo build --release)   # wearctl
```

Tests, lint and format per component:

```bash
(cd components/fleet-node && cargo test --workspace && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check)
```

## Usage

```bash
target/release/wearctl snapshot                                # record each drive's wear
target/release/fleetctl status --config config/nodes/<host>.toml   # what needs attention here
target/release/fleetctl projects --config config/nodes/<host>.toml --sort build
target/release/fleetctl serve --config config/nodes/<host>.toml    # node manager (and hub)
target/release/fleetctl update --config config/nodes/<host>.toml   # pull, build, stage
```

Each node has its configuration in `config/nodes/<host>.toml`
(paths, not secrets). Setting up node managers, the hub,
terminals, TLS and services, with a check after each stage:
[docs/fleet-setup.md](docs/fleet-setup.md). Wear readings and
their meaning: [docs/wear-status.md](docs/wear-status.md) and
[docs/wear-summary.md](docs/wear-summary.md). Certificates:
[docs/tls-runbook.md](docs/tls-runbook.md). Browser checks of the
console: [docs/browser-tests.md](docs/browser-tests.md).

## Copyright

Copyright (c) 2026 Michael A Wright

## License

MIT. See [`LICENSE`](LICENSE) and [`COPYRIGHT`](COPYRIGHT).
