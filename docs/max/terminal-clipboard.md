# Terminal copy and paste, checked on max

Step max-terminal-clipboard, 2026-12-29. Chrome on max, driven
through the Claude in Chrome extension, console at
`https://192.168.1.96:7600/`. Two test tmux sessions on max
(`cliptest-a`, `cliptest-b`, started in `/tmp`, removed after,
with their tmux buffers). The clipboard is the browser's, so on
max it is the Mac clipboard, read with `pbpaste`.

| Case | Result |
| --- | --- |
| Drag to select, Cmd-C | pass: the selection stays highlighted, the bar says "Copied 26 characters", `pbpaste` gives the text |
| Cmd-V into the other session | pass: the text arrives as one bracketed paste (zsh highlights it, nothing runs) |
| tmux copy reaches the browser (OSC 52) | pass: tmux sends `ESC ] 52 ; ; <base64>` to the browser client (max's tmux: `set-clipboard external`, `terminal-features xterm*:clipboard`; client features include `clipboard`) |
| tmux mouse copy (`mouse on` in the test session) | pass: a plain drag is tmux's selection; on release the copy reaches the Mac clipboard at once, notice "Copied 26 characters from max cliptest-a" |
| Copy from the session with no key or click | held, then pass: Chrome holds `navigator.clipboard.writeText` until its window has focus (here the Terminal app was in front); after 1.5 s the bar says "Copy from max cliptest-b waiting: click or press a key in the terminal to finish it", and one click finished it ("Copied 20 characters from max cliptest-b") |
| Program asks to read the clipboard (`OSC 52 ; c ; ?`) | pass: refused with a notice; nothing was written back to the session |
| Option-drag while tmux has the mouse | not verified: the extension's drag does not send the Option key (`altKey` false in the page) |
| Session on another node | not checked: it would mean attaching to (and resizing) a session on another machine. The path is the same: every session is in the same browser page, using the same clipboard |
| Ctrl-Shift-C / Ctrl-Shift-V (off a Mac) | not checked: needs a Linux or Windows browser |

A program inside tmux cannot set the clipboard on max:
`set-clipboard external` passes only tmux's own copies. That is the
node's tmux configuration, left as it is.
