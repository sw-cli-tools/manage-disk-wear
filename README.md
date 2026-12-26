

## Fleet console (in progress)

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

Edit `config/node.toml` first: the node's name and the
directories that hold its project checkouts.
