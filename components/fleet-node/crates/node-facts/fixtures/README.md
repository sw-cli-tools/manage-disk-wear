# node-facts fixtures

Command outputs the parser tests replay.

- `linux-df.txt`, `linux-mounts.txt`: based on a capture from a
  Linux machine (`df -kP`, `/proc/self/mounts`), trimmed, with
  the `/home`, `/mnt/archive disk`, and cgroup rows added by hand
  to cover btrfs, a mount point with a space, and a zero-size
  entry.
- `macos-df.txt`, `macos-mount.txt`, `macos-boottime.txt`: real
  captures from max (MacBook Pro M1 Max, macOS 26.5) taken
  2026-12-26 with `df -kP`, `mount`, and `sysctl -n
  kern.boottime`. One row was added by hand at the end of
  `macos-df.txt` and `macos-mount.txt`: the external volume
  `/dev/disk6s1` on `/Volumes/Build Scratch`, to cover a mount
  point with a space (max had no external volume mounted). The
  real output matched the formats the parsers were written for;
  no parser change was needed.
