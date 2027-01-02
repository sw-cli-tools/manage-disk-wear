# Terminal session picker, checked on max

Step max-terminal-picker, 2026-12-29, at 53accec. Chrome on max,
driven through the Claude in Chrome extension, console at
`https://192.168.1.96:7600/`, Terminal view. The owner entered the
token. No session was picked, so none was started (`tmux ls`
afterwards: only the owner's own session).

| Check | Result |
| --- | --- |
| Picker replaces the drop-down | pass: a button "Choose a session or a checkout" and no `<select>` in the bar |
| Panel opens with the search box focused | pass: 222 of 222 entries, grouped by node; "max (offline)" listed as a note (its scan was running after the restart) |
| Search "etal gpu" | pass: 3 of 222, `X_eTaL-gpu` on three nodes |
| Kind "Live sessions" | pass: 4 of 222 (dory2, memberward, music-pipe-rs, evolving-game) |
| "With an agent" | pass: 2 of 222 |
| Sort "attached first" | pass: the attached claude session first |
| Sort by name | pass; "new: home directory" rows sort first |
| Keeps its place across a refresh | pass: list scrolled to 1500 px, the page refreshed (30 s), the panel stayed open, same scroll position, same first row, the list was not rebuilt |
| Up/Down, Escape | pass: highlight moves; Escape closes the panel and returns focus to the button |

Not checked: Enter on a row and clicking a row (either opens a
session; a "new:" row starts one), the redraw path when entries
change while the panel is open (it keeps the scroll position by
code, not seen here), narrow windows, light mode.

Note: after a node manager restart the page must be reloaded to
get new console code; changing only the `#` part of the address
does not reload it.
