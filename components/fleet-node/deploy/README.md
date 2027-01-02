# Running the node manager as a service

Examples only: edit the paths, user, and node name before use.
Nothing here has been installed on a real node yet.

- `fleetctl.service`: systemd unit for an Arch Linux node.
  Copy to `/etc/systemd/system/`, then
  `systemctl enable --now fleetctl`.
- `local.fleetctl.plist`: launchd agent for a Mac. Copy to
  `~/Library/LaunchAgents/`, then
  `launchctl load ~/Library/LaunchAgents/local.fleetctl.plist`.

Both run `fleetctl serve` through a `current` symlink, so a new
build is staged in its own versioned directory and switched by
swapping the symlink, never by overwriting the running binary.

The node manager writes no state. Its only output is a few lines
on stderr: the journal on Linux; on a Mac the plist sends it to
`/tmp`, which is cleared at restart. Point `StandardErrorPath` at
a RAM disk or an Arch-backed path if you want to keep it.

To serve the LAN, set `[serve] bind` in `config/node.toml` to the
node's private address and `token_file` to a file holding a long
random token, readable only by the service user. Without a token
file the node manager refuses any address that is not loopback.

`docs/fleet-setup.md` covers tokens, the hub, terminals, and TLS
step by step.
