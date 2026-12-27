# Fixtures

- `list-panes.txt`: hand-written in the shape of
  `tmux list-panes -a -F` with the fields of `list.rs` (tmux 3.4
  on Linux was used to confirm the shape). The second-to-last
  line has the separator inside a path.
- `ps-linux.txt`: hand-written in the shape of
  `ps -A -o tty=,stat=,args=` from procps on Linux (confirmed
  against real output; the agent command lines are invented).
- `ps-macos.txt`: hand-written from the macOS `ps` manual. Not
  yet compared with a real Mac.
