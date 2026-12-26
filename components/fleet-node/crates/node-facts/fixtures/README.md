# node-facts fixtures

Command outputs the parser tests replay.

- `linux-df.txt`, `linux-mounts.txt`: based on a capture from a
  Linux machine (`df -kP`, `/proc/self/mounts`), trimmed, with
  the `/home`, `/mnt/archive disk`, and cgroup rows added by hand
  to cover btrfs, a mount point with a space, and a zero-size
  entry.
- `macos-df.txt`, `macos-mount.txt`, `macos-boottime.txt`:
  written by hand from the documented output formats of
  `df -kP`, `mount`, and `sysctl -n kern.boottime` on macOS.
  They are NOT captures. Replace them with real output from max
  or super the first time `fleetctl system` runs on a Mac, and
  fix the parsers if the real output differs.
