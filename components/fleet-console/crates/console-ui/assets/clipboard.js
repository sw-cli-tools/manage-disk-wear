// Copy and paste for the Terminal view (ISSUE-16). The clipboard
// is the browser's, the one of the machine the console is open
// on, so a copy in a session on one node pastes into a session on
// any other node, and into other apps.
//
// - Cmd-C (Ctrl-Shift-C off a Mac) copies the selection.
// - Cmd-V pastes through the browser's own paste event, which
//   xterm turns into one bracketed paste; Ctrl-Shift-V does the
//   same off a Mac.
// - A session may set the clipboard with OSC 52 (tmux copy mode
//   with set-clipboard, editors, CLIs). It may never read it: a
//   read request is refused and nothing is sent back.

/** The most a single copy may hold, in characters. */
export const MAX_COPY = 1_000_000;

const MAC = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

/** Put `text` on the browser clipboard and say so. */
async function put(text, notify, from) {
  if (!text) return;
  if (text.length > MAX_COPY) {
    notify(`Not copied: ${text.length} characters is over the ${MAX_COPY} limit`, "warn");
    return;
  }
  const done = `Copied ${text.length} character${text.length === 1 ? "" : "s"}${from}`;
  // A browser may hold a write back until its window has focus
  // (Chrome does, for a copy that came from the session and not
  // from a key). Then the copy waits for the next click or key in
  // the terminal, which finishPending() completes.
  let settled = false;
  const held = setTimeout(() => {
    if (settled) return;
    pending = { text, done };
    notify(`Copy${from} waiting: click or press a key in the terminal to finish it`, "warn");
  }, 1500);
  try {
    await navigator.clipboard.writeText(text);
    settled = true;
    clearTimeout(held);
    if (pending?.text === text) pending = null;
    notify(done);
  } catch (err) {
    settled = true;
    clearTimeout(held);
    notify(`Not copied: the browser refused the clipboard (${err?.name ?? err})`, "warn");
  }
}

/** A copy the browser held back, waiting for a click or key. */
let pending = null;

/** Finish a held-back copy; call from a click or key handler,
 *  where the browser allows the write. */
export function finishPending(notify) {
  if (!pending) return;
  const { text, done } = pending;
  pending = null;
  navigator.clipboard.writeText(text).then(
    () => notify(done),
    (err) => notify(`Not copied: the browser refused the clipboard (${err?.name ?? err})`, "warn"),
  );
}

/** Handle a copy or paste key. Returns true when the key was
 *  handled here (the caller then keeps it from the session). */
export function clipboardKey(event, term, notify) {
  if (event.type !== "keydown") return false;
  const key = event.key.toLowerCase();
  const copy = MAC ? event.metaKey && !event.ctrlKey && key === "c" : event.ctrlKey && event.shiftKey && key === "c";
  if (copy) {
    // Without a selection, Cmd-C does nothing; Ctrl-Shift-C must
    // still not reach the session as Ctrl-C.
    if (term.hasSelection()) {
      event.preventDefault();
      put(term.getSelection(), notify, "");
    } else if (!MAC) {
      event.preventDefault();
      notify("Nothing selected: drag to select (Shift-drag if the program uses the mouse)", "warn");
    }
    return true;
  }
  if (!MAC && event.ctrlKey && event.shiftKey && key === "v") {
    event.preventDefault();
    navigator.clipboard.readText().then(
      (text) => text && term.paste(text),
      (err) => notify(`Not pasted: the browser refused the clipboard (${err?.name ?? err})`, "warn"),
    );
    return true;
  }
  return false;
}

/** Decode OSC 52's base64 payload as UTF-8; null if it is not. */
function decode(payload) {
  try {
    const bytes = Uint8Array.from(atob(payload), (c) => c.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return null;
  }
}

/** Let the session set the browser clipboard with OSC 52
 *  ("52;<targets>;<base64>"). `label()` names the session in the
 *  notice. Returns the handler's disposable. */
export function watchOsc52(term, notify, label) {
  return term.parser.registerOscHandler(52, (data) => {
    const at = data.indexOf(";");
    const payload = at < 0 ? "" : data.slice(at + 1);
    if (payload === "?") {
      // A request to read the clipboard: refused, never answered.
      notify("A program in this session asked to read the clipboard; refused", "warn");
      return true;
    }
    // An empty payload asks to clear: the browser clipboard is left alone.
    if (!payload) return true;
    if (payload.length > Math.ceil(MAX_COPY * 4 / 3) + 4) {
      notify("Not copied: the session's copy is over the size limit", "warn");
      return true;
    }
    const text = decode(payload);
    if (text === null) notify("Not copied: the session sent a copy that is not text", "warn");
    else put(text, notify, ` from ${label()}`);
    return true;
  });
}
