// Session picker for the Terminal view (PTY-6, ISSUE-15): a button
// that shows the current session and opens a panel with a search
// box, filters and sorting over every session and checkout in the
// fleet. The panel is built once; a refresh replaces only the list,
// and only when its entries changed, keeping the search text, the
// filters and the scroll position.

import { el } from "/assets/util.js";
import { hostSpan, projectSpan } from "/assets/colors.js";

const KINDS = [
  ["", "Every kind"],
  ["session", "Live sessions"],
  ["checkout", "New in a checkout"],
  ["home", "Home directory"],
];

const SORTS = [
  ["recent", "Recently used"],
  ["node", "Sort by node"],
  ["name", "Sort by name"],
  ["path", "Sort by path"],
  ["attached", "Sort: attached first"],
];

/** Where this browser keeps when each session was last opened in
 *  the console, and the sort chosen: both survive a reload. */
const RECENT_KEY = "fleet.terminal.recent";
const SORT_KEY = "fleet.terminal.sort";
/** How many sessions are remembered. */
const RECENT_MAX = 50;

/** Last use per session key, in milliseconds; empty if unreadable. */
export function lastUses() {
  try {
    return JSON.parse(localStorage.getItem(RECENT_KEY) ?? "{}") ?? {};
  } catch {
    return {};
  }
}

/** Note that the session `key` was opened now. */
export function noteUse(key) {
  if (!key) return;
  const uses = { ...lastUses(), [key]: Date.now() };
  const kept = Object.entries(uses).sort((a, b) => b[1] - a[1]).slice(0, RECENT_MAX);
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(Object.fromEntries(kept)));
  } catch {
    // Storage full or refused: the order is then only by node.
  }
}

/** Text the search box matches against, lower case. */
const haystack = (item) => [item.node, item.name, item.path, item.agent, item.command, item.label].filter(Boolean).join(" ").toLowerCase();

/** The items the controls let through, in the chosen order. */
function visible(items, controls) {
  const words = controls.search.value.toLowerCase().split(/\s+/).filter(Boolean);
  const node = controls.node.value;
  const kind = controls.kind.value;
  const agent = controls.agent.checked;
  const kept = items.filter((item) =>
    (!node || item.node === node) &&
    (!kind || item.kind === kind) &&
    (!agent || item.agent) &&
    words.every((word) => item.text.includes(word)),
  );
  const by = controls.sort.value;
  const used = by === "recent" ? lastUses() : {};
  const when = (item) => used[item.key] ?? 0;
  const text = (item) => (by === "path" ? item.path ?? "~" : item.name ?? item.path ?? "~").toLowerCase();
  return kept.sort((a, b) =>
    by === "recent" ? when(b) - when(a) || a.order - b.order
      : by === "attached" ? (b.attached ? 1 : 0) - (a.attached ? 1 : 0) || a.order - b.order
      : by === "node" ? a.order - b.order
      : text(a).localeCompare(text(b)) || a.node.localeCompare(b.node),
  );
}

/** Create the picker. `onPick(index)` gets the chosen item's
 *  index in the order of the groups given to `update`. */
export function createPicker(onPick) {
  const current = el("button", { type: "button", class: "picker-current", "aria-haspopup": "listbox", "aria-expanded": "false" }, "Choose a session or a checkout");
  const controls = {
    search: el("input", { type: "search", placeholder: "Search name, path, agent", "aria-label": "Search sessions", autocomplete: "off", spellcheck: "false" }),
    node: el("select", { "aria-label": "Node" }, el("option", { value: "" }, "Every node")),
    kind: el("select", { "aria-label": "Kind" }, KINDS.map(([value, label]) => el("option", { value }, label))),
    agent: el("input", { type: "checkbox" }),
    sort: el("select", { "aria-label": "Sort" }, SORTS.map(([value, label]) => el("option", { value }, label))),
  };
  const list = el("div", { class: "picker-list", role: "listbox", "aria-label": "Sessions" });
  const count = el("div", { class: "picker-count muted" });
  const notes = el("div", { class: "picker-notes muted" });
  const panel = el(
    "div",
    { class: "picker-panel", hidden: true },
    el("div", { class: "picker-controls" }, controls.search, controls.node, controls.kind, el("label", { class: "picker-check" }, controls.agent, " With an agent"), controls.sort),
    list,
    count,
    notes,
  );
  const root = el("div", { class: "picker" }, current, panel);
  const none = { hosts: new Map(), projects: new Map() };
  const state = { items: [], shown: [], active: 0, signature: "", nodes: "", key: "", colors: none };

  function draw() {
    const top = list.scrollTop;
    state.shown = visible(state.items, controls);
    state.active = Math.min(state.active, Math.max(state.shown.length - 1, 0));
    const byNode = controls.sort.value === "node";
    let last = "";
    const rows = [];
    state.shown.forEach((item, at) => {
      if (byNode && item.node !== last) rows.push(el("div", { class: "picker-group" }, hostSpan((last = item.node), state.colors.hosts)));
      const row = el(
        "div",
        { class: `picker-item${at === state.active ? " active" : ""}${item.key === state.key ? " current" : ""}`, role: "option", "aria-selected": String(at === state.active), title: item.path ?? "" },
        el("span", { class: "picker-name" }, item.kind === "home" ? "new: home directory" : [item.kind === "session" ? "" : "new: ", projectSpan(item.name, state.colors.projects)]),
        el(
          "span",
          { class: "picker-meta" },
          byNode ? null : hostSpan(item.node, state.colors.hosts),
          [byNode ? "" : " ", item.agent || item.command || "", item.attached ? "attached" : ""].filter(Boolean).join("  "),
        ),
        el("span", { class: "picker-path" }, item.path ?? ""),
      );
      row.addEventListener("mousedown", (event) => event.preventDefault());
      row.addEventListener("click", () => pick(item));
      rows.push(row);
    });
    list.replaceChildren(...rows);
    // Keep the place: the list is replaced, its scroll position is not.
    list.scrollTop = top;
    count.textContent = `${state.shown.length} of ${state.items.length}`;
  }

  function pick(item) {
    close();
    if (item) onPick(item.index);
  }

  function open() {
    panel.hidden = false;
    current.setAttribute("aria-expanded", "true");
    draw();
    controls.search.focus();
    controls.search.select();
  }

  function close() {
    panel.hidden = true;
    current.setAttribute("aria-expanded", "false");
  }

  function move(by) {
    if (state.shown.length === 0) return;
    state.active = (state.active + by + state.shown.length) % state.shown.length;
    draw();
    list.querySelector(".picker-item.active")?.scrollIntoView({ block: "nearest" });
  }

  current.addEventListener("click", () => (panel.hidden ? open() : close()));
  controls.search.addEventListener("input", () => { state.active = 0; list.scrollTop = 0; draw(); });
  // The sort chosen last time, else the first: recently used.
  try {
    const saved = localStorage.getItem(SORT_KEY);
    if (SORTS.some(([value]) => value === saved)) controls.sort.value = saved;
  } catch {
    // No storage: the default sort.
  }
  controls.sort.addEventListener("change", () => {
    try {
      localStorage.setItem(SORT_KEY, controls.sort.value);
    } catch {
      // No storage: the choice lasts until the page reloads.
    }
  });
  for (const control of [controls.node, controls.kind, controls.agent, controls.sort]) {
    control.addEventListener("change", () => { state.active = 0; list.scrollTop = 0; draw(); });
  }
  panel.addEventListener("keydown", (event) => {
    if (event.key === "Escape") { event.preventDefault(); close(); current.focus(); }
    else if (event.key === "ArrowDown" || event.key === "ArrowUp") { event.preventDefault(); move(event.key === "ArrowDown" ? 1 : -1); }
    else if (event.key === "Enter" && event.target !== controls.sort) { event.preventDefault(); pick(state.shown[state.active]); }
  });
  document.addEventListener("mousedown", (event) => { if (!panel.hidden && !root.contains(event.target)) close(); });

  /** New entries: `groups` is [{ node, label, items }], items with
   *  kind, name, path, agent, command, attached, key. Nothing is
   *  redrawn when nothing changed. `key` is the current session;
   *  `colors` holds a color per host and per project. */
  function update(groups, key, colors = none) {
    state.colors = colors;
    const items = [];
    groups.forEach((group) => group.items.forEach((item) => items.push({ ...item, node: group.node, index: items.length, order: items.length })));
    for (const item of items) item.text = haystack(item);
    state.key = key;
    const here = items.find((item) => item.key === key);
    current.replaceChildren(
      ...(here
        ? [hostSpan(here.node, colors.hosts), ": ", here.kind === "home" ? "home directory" : projectSpan(here.name, colors.projects)]
        : [key ? "(current session)" : "Choose a session or a checkout"]),
    );
    const nodes = groups.map((group) => group.node).join("|");
    if (nodes !== state.nodes) {
      const chosen = controls.node.value;
      controls.node.replaceChildren(el("option", { value: "" }, "Every node"), ...groups.map((group) => el("option", { value: group.node }, group.node)));
      controls.node.value = groups.some((group) => group.node === chosen) ? chosen : "";
      state.nodes = nodes;
    }
    notes.replaceChildren(...groups.filter((group) => group.label !== group.node).map((group) => el("div", {}, group.label)));
    const signature = JSON.stringify(items.map((item) => [item.key, item.label, item.agent, item.attached]));
    if (signature === state.signature) {
      // Only the current mark may have moved.
      if (!panel.hidden) list.querySelectorAll(".picker-item").forEach((row, at) => row.classList.toggle("current", state.shown[at]?.key === key));
      return;
    }
    state.signature = signature;
    state.items = items;
    if (!panel.hidden) draw();
  }

  return { root, update, open, close };
}
