// Terminal view (PTY-1, PTY-6): one terminal on screen at a time,
// with a switcher over every tmux session and checkout in the
// fleet. The browser talks only to the hub, which relays to the
// node. Closing or switching ends only this view of a session:
// the tmux session and whatever runs in it keep going.

import { el, api, token, readState, writeState, agentText } from "/assets/util.js";
import { createPicker, lastUses, noteUse } from "/assets/picker.js";
import { clipboardKey, finishPending, watchOsc52 } from "/assets/clipboard.js";
import { hostColors, hostSpan, projectColors, projectSpan } from "/assets/colors.js";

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

/** Show a message in the bar. `text` may be a function that builds
 *  it from the current colors; it is built again when they change. */
function say(text, level = "") {
  if (!live) return;
  live.said = { text, level };
  const parts = typeof text === "function" ? text(live.colors ?? { hosts: new Map(), projects: new Map() }) : text;
  live.parts.state.replaceChildren(...[parts].flat());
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
    noteUse(live.key);
    show(target);
    message.persistent
      ? say((c) => [hostSpan(target.node, c.hosts), ": tmux session ", projectSpan(message.session, c.projects)])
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

const FIELDS = [
  ["cli", "Agent CLI", "claude, codex, antigravity, opencode, ..."],
  ["model", "Model", "as the CLI or provider names it"],
  ["provider", "Provider", "Claude, ChatGPT, Z.ai, a local server, ..."],
  ["runs_on", "Model runs on", "cloud, or a node name"],
  ["note", "Note", ""],
];

/** Show what the current session runs, and whether it can be
 *  declared (only a tmux session can carry a declaration). */
function showAgent() {
  const session = live.target?.session ? live.sessions.get(live.key) : null;
  const agent = session?.agent;
  live.parts.agent.textContent = agent ? `${agentText(agent)} (${agent.declared ? "declared" : "detected"})` : session ? "agent not known" : "";
  live.parts.declare.hidden = !session;
}

/** The dialog that declares the current session's agent and
 *  model (CAT-7). Saving replaces the declaration whole. */
function declareDialog() {
  const session = live.sessions.get(live.key);
  const { node, session: name } = live.target;
  const inputs = FIELDS.map(([key, label, hint]) => {
    const input = el("input", { id: `declare-${key}`, value: session?.agent?.declared ? session.agent[key] ?? "" : "", placeholder: hint, maxlength: key === "note" ? 200 : 80, autocomplete: "off" });
    return { key, input, row: [el("label", { for: `declare-${key}` }, label), input] };
  });
  const error = el("p", { class: "error", hidden: true, role: "alert" });
  const cancel = el("button", { type: "button" }, "Cancel");
  const form = el(
    "form",
    {},
    el("h2", {}, `What runs in ${name} on ${node}`),
    el("p", {}, "Declared values replace detected ones. Leave a field empty if it is not known; empty everything to clear the declaration."),
    session?.agent && !session.agent.declared ? el("p", { class: "muted" }, `Detected now: ${agentText(session.agent)}`) : null,
    inputs.flatMap((i) => i.row),
    error,
    el("div", { class: "actions" }, cancel, " ", el("button", { type: "submit" }, "Save")),
  );
  const dialog = el("dialog", { class: "declare" }, form);
  const close = () => {
    dialog.close();
    dialog.remove();
    live?.term.focus();
  };
  cancel.addEventListener("click", close);
  dialog.addEventListener("cancel", close);
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    const body = Object.fromEntries(inputs.map((i) => [i.key, i.input.value.trim()]).filter(([, value]) => value));
    const answer = await api(`/api/sessions/${encodeURIComponent(node)}/${encodeURIComponent(name)}/agent`, body);
    if (answer.ok) {
      close();
      refreshSwitcher();
    } else {
      error.textContent = answer.data?.error ?? `HTTP ${answer.status}`;
      error.hidden = false;
    }
  });
  document.body.append(dialog);
  dialog.showModal();
}

/** Step to the next or previous entry of the switcher, in order of
 *  recent use: the current session is the latest, so one step down
 *  goes back to the session used before it, and one more returns. */
function step(by) {
  if (!live || entries.length === 0) return;
  const used = lastUses();
  const when = (entry) => used[keyOf(entry.target)] ?? 0;
  const order = entries.map((entry, at) => ({ entry, at })).sort((a, b) => when(b.entry) - when(a.entry) || a.at - b.at).map((x) => x.entry);
  const at = order.findIndex((entry) => keyOf(entry.target) === live.key);
  const next = order[(at + by + order.length) % order.length];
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
    picker: createPicker((index) => {
      const entry = entries[index];
      if (!entry) return;
      show(entry.target);
      connect(entry.target);
    }),
    state: el("span", { class: "state", role: "status" }, "Choose a session or a checkout."),
    reconnect: el("button", { type: "button", hidden: true }, "Reconnect"),
    agent: el("span", { class: "agent" }),
    clip: el("span", { class: "clip", role: "status", "aria-live": "polite" }),
    declare: el("button", { type: "button", hidden: true }, "Declare agent"),
    screen: el("div", { class: "terminal-screen" }),
  };
  root.replaceChildren(
    el(
      "div",
      { class: "terminal-view" },
      el("div", { class: "terminal-bar" }, parts.picker.root, parts.reconnect, parts.state, parts.agent, parts.declare, parts.clip, el("span", { class: "spacer" }), el("span", { class: "muted" }, el("kbd", {}, "Alt+Shift+Down"), " back to the last session, ", el("kbd", {}, /Mac/.test(navigator.platform) ? "Option-drag" : "Shift-drag"), " selects when the program uses the mouse")),
      parts.screen,
    ),
  );
  const term = new Terminal({
    cursorBlink: true,
    scrollback: 5000,
    fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, "DejaVu Sans Mono", monospace',
    fontSize: 13,
    theme: { background: "#101214" },
    // A drag with Option held selects text even when tmux or the
    // program in the session has turned on mouse reporting.
    macOptionClickForcesSelection: true,
  });
  const fit = new FitAddon.FitAddon();
  term.loadAddon(fit);
  term.open(parts.screen);
  fit.fit();
  const encoder = new TextEncoder();
  term.onData((text) => send(encoder.encode(text)));
  term.onBinary((text) => send(Uint8Array.from(text, (c) => c.charCodeAt(0))));
  term.onResize(({ cols, rows }) => send(JSON.stringify({ type: "resize", cols, rows })));
  const notify = (text, level = "") => {
    parts.clip.textContent = text;
    parts.clip.className = `clip ${level}`;
    clearTimeout(parts.clipTimer);
    parts.clipTimer = setTimeout(() => { parts.clip.textContent = ""; }, 4000);
  };
  term.attachCustomKeyEventHandler((event) => {
    if (event.type === "keydown") finishPending(notify);
    return clipboardKey(event, term, notify) ? false : shortcut(event);
  });
  parts.screen.addEventListener("mousedown", () => finishPending(notify));
  watchOsc52(term, notify, () => (live?.target ? `${live.target.node} ${live.target.session ?? "session"}` : "the session"));
  const observer = new ResizeObserver(() => fit.fit());
  observer.observe(parts.screen);
  parts.reconnect.addEventListener("click", () => live.target && connect(live.target));
  parts.declare.addEventListener("click", declareDialog);
  live = { term, fit, observer, parts, socket: null, key: "", target: null, failed: false, fleet: null, asks: 0, sessions: new Map() };
}

/** Rebuild the switcher: per online node its live tmux sessions,
 *  then the checkouts that have no session yet. */
async function refreshSwitcher() {
  const mine = live;
  // Answers can arrive out of order; only the latest ask counts.
  const asked = ++mine.asks;
  const groups = await Promise.all(
    mine.fleet.nodes.map(async (node) => {
      if (!node.online) return { node: node.name, label: `${node.name} (offline)`, items: [] };
      const answer = await api(`/api/sessions/${encodeURIComponent(node.name)}`);
      if (!answer.ok) {
        const why = answer.data?.error ?? `HTTP ${answer.status}`;
        return { node: node.name, label: `${node.name} (${why.includes("disabled") ? "terminals disabled on this node" : `no terminals: ${why}`})`, items: [] };
      }
      // A node that lists sessions but serves no terminals.
      if (answer.data.terminals === false) return { node: node.name, label: `${node.name} (terminals disabled on this node)`, items: [] };
      const sessions = answer.data.sessions.map((s) => ({
        label: `${s.name}  [${agentText(s.agent) || (s.command ?? "?")}${s.attached ? ", attached" : ""}]  ${s.cwd ?? ""}`,
        target: { node: node.name, session: s.name },
        session: s,
        kind: "session",
        name: s.name,
        path: s.cwd,
        agent: agentText(s.agent),
        command: s.command,
        attached: Boolean(s.attached),
      }));
      const taken = new Set(answer.data.sessions.map((s) => s.name));
      const checkouts = (node.report?.placements ?? [])
        .filter((p) => !answer.data.tmux || !taken.has(sessionName(p.path)))
        .map((p) => ({ label: `new: ${p.path}`, target: { node: node.name, path: p.path }, kind: "checkout", name: p.path.split("/").filter(Boolean).pop(), path: p.path }));
      const home = { label: "new: home directory", target: { node: node.name }, kind: "home" };
      return { node: node.name, label: answer.data.tmux ? node.name : `${node.name} (no tmux: sessions do not persist)`, items: [...sessions, ...checkouts, home] };
    }),
  );
  if (live !== mine || mine.asks !== asked) return;
  entries = groups.flatMap((group) => group.items);
  mine.sessions = new Map(entries.filter((entry) => entry.session).map((entry) => [keyOf(entry.target), entry.session]));
  showAgent();
  // One color per host (italic) and per project (bold), the same in
  // the picker and the bar.
  const projects = entries.filter((entry) => entry.kind !== "home").map((entry) => entry.name);
  mine.colors = { hosts: hostColors(mine.fleet.nodes.map((node) => node.name)), projects: projectColors(projects) };
  if (typeof mine.said?.text === "function") say(mine.said.text, mine.said.level);
  mine.parts.picker.update(
    groups.map((group) => ({ node: group.node, label: group.label, items: group.items.map((item) => ({ ...item, key: keyOf(item.target) })) })),
    mine.key,
    mine.colors,
  );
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
