# Fixtures

- `list-panes.txt`: hand-written in the shape of
  `tmux list-panes -a -F` with the fields of `list.rs` (tmux 3.4
  on Linux was used to confirm the shape). The second-to-last
  line has the separator inside a path.
- `ps-linux.txt`: hand-written in the shape of
  `ps -A -o tty=,stat=,args=` from procps on Linux (confirmed
  against real output; the agent command lines are invented).
- `ps-macos.txt`: a real capture of `ps -A -o tty=,stat=,args=`
  on max (macOS 26.5), trimmed to two system lines and five tmux
  panes: four agent CLIs started from a zsh prompt, one idle
  shell. Gemini runs as a node script and shows two foreground
  processes per terminal.
