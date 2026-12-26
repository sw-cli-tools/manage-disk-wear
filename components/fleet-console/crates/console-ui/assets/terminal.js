// Terminal view (PTY-1, PTY-6): one terminal on screen at a time,
// with a switcher over every tmux session and checkout in the
// fleet. The browser talks only to the hub, which relays to the
// node. Closing or switching ends only this view of a session:
// the tmux session and whatever runs in it keep going.

import { el, api, token, readState, writeState } from "/assets/util.js";

/** The one live terminal: { term, fit, socket, key, parts }. */
let live = null;
/** Switcher entries in order, for the step-through shortcut. */
let entries = [];

/** tmux session name for a directory, as the node derives it. */
function sessionName(path) {
  const base = path.split("/").filter(Boolean).pop() ?? "";
  return base.replace(/[^A-Za-z0-9_-]/g, "_").slice(0, 64) || "console";
}

const keyOf = (target) => `${target.node}|${target.session ?? ""}|${target.path ?? ""}`;

function targetOf(state) {
  const pick = (name) => state.get(name) || undefined;
  return state.get("node") ? { node: state.get("node"), session: pick("session"), path: pick("path") } : null;
}

function show(target) {
  const state = new URLSearchParams();
  for (const [name, value] of Object.entries(target)) if (value) state.set(name, value);
  writeState("terminal", state);
}

function say(text, level = "") {
  if (!live) return;
  live.parts.state.textContent = text;
  live.parts.state.className = `state ${level}`;
}

/** Close the connection and forget the terminal (view left). */
export function leave() {
  if (!live) return;
  live.socket?.close();
  live.observer.disconnect();
  live.term.dispose();
  live = null;
}

function send(data) {
  if (live?.socket?.readyState === WebSocket.OPEN) live.socket.send(data);
}

function control(message) {
  if (message.type === "hello") {
    const target = { node: live.target.node, session: message.session ?? undefined, path: message.session ? undefined : live.target.path };
    live.target = target;
    live.key = keyOf(target);
    show(target);
    message.persistent
      ? say(`${target.node}: tmux session ${message.session}`)
      : say(`${target.node}: plain shell in ${message.cwd}. tmux is not installed there, so this session ends when you leave`, "warn");
    refreshSwitcher();
  } else if (message.type === "exit") {
    say("Session ended.", "warn");
  } else if (message.type === "error") {
    live.failed = true;
    say(message.message, "error");
  }
}

function connect(target) {
  live.socket?.close();
  live.term.reset();
  live.target = target;
  live.key = keyOf(target);
  live.failed = false;
  say(`Connecting to ${target.node}...`);
  const query = new URLSearchParams({ node: target.node, cols: live.term.cols, rows: live.term.rows });
  if (target.session) query.set("session", target.session);
  if (target.path) query.set("path", target.path);
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  const socket = new WebSocket(`${scheme}://${location.host}/api/terminal?${query}`);
  socket.binaryType = "arraybuffer";
  live.socket = socket;
  socket.addEventListener("open", () => socket.send(JSON.stringify({ type: "auth", token: token() })));
  socket.addEventListener("message", (event) => {
    if (live?.socket !== socket) return;
    typeof event.data === "string" ? control(JSON.parse(event.data)) : live.term.write(new Uint8Array(event.data));
  });
  socket.addEventListener("close", () => {
    if (live?.socket !== socket) return;
    live.parts.reconnect.hidden = false;
    if (!live.failed && live.parts.state.className.trim() === "state") say("Disconnected. The tmux session, if any, is still running.", "warn");
  });
  live.parts.reconnect.hidden = true;
  live.term.focus();
}

/** Step to the next or previous entry of the switcher. */
function step(by) {
  if (!live || entries.length === 0) return;
  const at = entries.findIndex((entry) => keyOf(entry.target) === live.key);
  const next = entries[(at + by + entries.length) % entries.length];
  show(next.target);
  connect(next.target);
  refreshSwitcher();
}

function shortcut(event) {
  const hit = event.type === "keydown" && event.altKey && event.shiftKey && (event.key === "ArrowDown" || event.key === "ArrowUp");
  if (hit) {
    event.preventDefault();
    step(event.key === "ArrowDown" ? 1 : -1);
  }
  return !hit;
}

function build(root) {
  const parts = {
    select: el("select", { "aria-label": "Session" }),
    state: el("span", { class: "state", role: "status" }, "Choose a session or a checkout."),
    reconnect: el("button", { type: "button", hidden: true }, "Reconnect"),
    screen: el("div", { class: "terminal-screen" }),
  };
  root.replaceChildren(
    el(
      "div",
      { class: "terminal-view" },
      el("div", { class: "terminal-bar" }, parts.select, parts.reconnect, parts.state, el("span", { class: "spacer" }), el("span", { class: "muted" }, el("kbd", {}, "Alt+Shift+Up/Down"), " switches session")),
      parts.screen,
    ),
  );
  const term = new Terminal({
    cursorBlink: true,
    scrollback: 5000,
    fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, "DejaVu Sans Mono", monospace',
    fontSize: 13,
    theme: { background: "#101214" },
  });
  const fit = new FitAddon.FitAddon();
  term.loadAddon(fit);
  term.open(parts.screen);
  fit.fit();
  const encoder = new TextEncoder();
  term.onData((text) => send(encoder.encode(text)));
  term.onBinary((text) => send(Uint8Array.from(text, (c) => c.charCodeAt(0))));
  term.onResize(({ cols, rows }) => send(JSON.stringify({ type: "resize", cols, rows })));
  term.attachCustomKeyEventHandler(shortcut);
  const observer = new ResizeObserver(() => fit.fit());
  observer.observe(parts.screen);
  parts.select.addEventListener("change", () => {
    const entry = entries[Number(parts.select.value)];
    if (!entry) return;
    show(entry.target);
    connect(entry.target);
  });
  parts.reconnect.addEventListener("click", () => live.target && connect(live.target));
  live = { term, fit, observer, parts, socket: null, key: "", target: null, failed: false, fleet: null, asks: 0 };
}

/** Rebuild the switcher: per online node its live tmux sessions,
 *  then the checkouts that have no session yet. */
async function refreshSwitcher() {
  const mine = live;
  // Answers can arrive out of order; only the latest ask counts.
  const asked = ++mine.asks;
  const groups = await Promise.all(
    mine.fleet.nodes.map(async (node) => {
      if (!node.online) return { label: `${node.name} (offline)`, items: [] };
      const answer = await api(`/api/sessions/${encodeURIComponent(node.name)}`);
      if (!answer.ok) {
        const why = answer.data?.error ?? `HTTP ${answer.status}`;
        return { label: `${node.name} (${why.includes("disabled") ? "terminals disabled on this node" : `no terminals: ${why}`})`, items: [] };
      }
      const sessions = answer.data.sessions.map((s) => ({
        label: `${s.name}  [${s.command ?? "?"}${s.attached ? ", attached" : ""}]  ${s.cwd ?? ""}`,
        target: { node: node.name, session: s.name },
      }));
      const taken = new Set(answer.data.sessions.map((s) => s.name));
      const checkouts = (node.report?.placements ?? [])
        .filter((p) => !answer.data.tmux || !taken.has(sessionName(p.path)))
        .map((p) => ({ label: `new: ${p.path}`, target: { node: node.name, path: p.path } }));
      const home = { label: "new: home directory", target: { node: node.name } };
      return { label: answer.data.tmux ? node.name : `${node.name} (no tmux: sessions do not persist)`, items: [...sessions, ...checkouts, home] };
    }),
  );
  if (live !== mine || mine.asks !== asked) return;
  entries = groups.flatMap((group) => group.items);
  let index = 0;
  const options = groups.map((group) =>
    el("optgroup", { label: group.label }, group.items.map((item) => {
      return el("option", { value: index++ }, item.label);
    })),
  );
  const known = entries.some((entry) => keyOf(entry.target) === mine.key);
  const placeholder = el("option", { value: "" }, mine.key ? "(current session)" : "Choose a session or a checkout");
  mine.parts.select.replaceChildren(...(known ? [] : [placeholder]), ...options);
  // Set the choice on the element: a "selected" attribute added
  // after an option was created does not move the selection.
  const at = entries.findIndex((entry) => keyOf(entry.target) === mine.key);
  mine.parts.select.value = at < 0 ? "" : String(at);
}

/** Draw or refresh the Terminal view. A refresh never touches a
 *  live connection; it only updates the switcher. */
export function render(root, fleet) {
  if (!live || !root.contains(live.parts.screen)) {
    leave();
    build(root);
  }
  live.fleet = fleet;
  const target = targetOf(readState());
  if (target && keyOf(target) !== live.key) connect(target);
  refreshSwitcher();
}

window.addEventListener("keydown", (event) => {
  if (live && !event.target.closest?.(".xterm")) shortcut(event);
});
