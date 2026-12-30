# Terminal colors and recent-use order, checked on max

Steps max-terminal-colors and max-terminal-recent, 2026-12-30.
Chrome on max, driven through the Claude in Chrome extension,
console at `https://192.168.1.96:7600/`.

## Colors (`console-ui/assets/colors.js`)

- Hosts, italic: named colors in host-name order. beast48 red,
  large12 green, max blue, super yellow; then violet, orange,
  brown, white. A first try spread pastel hues evenly; beast48 and
  super came out blue-green and green, too alike to tell apart.
- Projects, bold: each name, in name order, takes the hue (of 36)
  farthest from the names most like it, likeness being the Dice
  coefficient over letter pairs. On sample names,
  `manage-disk-wear` and `manage-disk-wear-2` landed 180 degrees
  apart and `agentrail` and `agentrail-rs` 170; unrelated names may
  share shades (`dory2` and `memberward` are both green).
- The same project on several hosts keeps one color.

| Case | Result |
| --- | --- |
| Picker, sorted by node | pass: host headings italic in the host's color, project names bold in theirs |
| Picker, sorted by name | pass: host on each row, italic in its color |
| Bar and picker button | pass: "beast48: memberward" and "beast48: tmux session memberward" with both colors |

## Recent use (`console-ui/assets/picker.js`, `terminal.js`)

This browser keeps (localStorage) when each session was last opened
in the console, 50 at most, and the sort chosen.

| Case | Result |
| --- | --- |
| Default sort after a reload | pass: "Recently used" |
| Alt+Shift+Down between beast48 memberward and super evolving-game | pass: three presses went super, beast48, super, beast48 |

The check cleared the console's localStorage for this origin first,
in the same Chrome profile the user browses with.
