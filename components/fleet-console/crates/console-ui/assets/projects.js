// Projects view: every placement in the fleet in one table, with
// search, sort, and filters. The view state lives in the URL hash
// so a filtered view can be bookmarked (PRJ-1..4).

import { el, bytes, day, ago, readState, writeState, agentText } from "/assets/util.js";
import { openClean } from "/assets/clean.js";
import { openLaunch } from "/assets/launch.js";
import { perHost } from "/assets/colors.js";

const COLUMNS = [
  { key: "project", label: "Project", get: (r) => r.project, cell: (r) => el("td", {}, r.project) },
  { key: "node", label: "Node", get: (r) => r.node, cell: (r) => el("td", {}, r.node, r.online ? null : [" ", el("span", { class: "tag warn" }, "offline")]) },
  { key: "agent", label: "Agent / model", get: (r) => r.agentText, cell: agentCell },
  { key: "total", label: "Total", get: (r) => r.total, num: true, cell: (r) => sizeCell(r, r.total) },
  { key: "build", label: "Build", get: (r) => r.build, num: true, cell: buildCell },
  { key: "built", label: "Last build", get: (r) => r.built, num: true, cell: builtCell },
  { key: "git", label: "Git", get: (r) => r.gitText, cell: (r) => el("td", {}, el("span", { class: `tag ${r.dirty ? "warn" : r.dirty === false ? "ok" : ""}` }, r.gitText)) },
  { key: "branch", label: "Branch", get: (r) => r.branch, cell: (r) => el("td", { class: "mono" }, r.branch) },
  { key: "saga", label: "Saga / step", get: (r) => r.sagaText, cell: (r) => el("td", {}, r.sagaText || el("span", { class: "muted" }, "none")) },
  { key: "commit", label: "Last commit", get: (r) => r.commit, cell: (r) => el("td", { class: r.commit ? null : "muted" }, day(r.commit)) },
  { key: "path", label: "Path", get: (r) => r.path, cell: (r) => el("td", { class: "path" }, r.path) },
];

/** Called after a cleanup deleted something. */
let afterClean = () => {};

/** A size cell. While the node is still measuring (just after it
 *  started), a size is either missing ("measuring...") or carried
 *  from the last scan, shown muted until measured again. */
function sizeCell(r, n) {
  if (!r.measuring) return el("td", { class: "num" }, bytes(n));
  if (n === null) return el("td", { class: "num muted", title: "The node is measuring this checkout" }, "measuring\u2026");
  return el("td", { class: "num muted", title: "Size from the last scan; the node is measuring it again" }, bytes(n));
}

/** Build output size, with the cleanup action where there is
 *  something to clean on a node that answers (CLN-3). */
/** When the checkout was last built on its node: the newest of its
 *  build directories. */
function builtCell(r) {
  if (!r.buildDirs) return el("td", { class: "num muted" }, "none");
  if (!r.builtKnown) return el("td", { class: "num muted", title: "This node's scanner predates build times: update it" }, "unknown");
  const stamp = new Date(r.built);
  const pad = (n) => String(n).padStart(2, "0");
  const text = `${stamp.getFullYear()}-${pad(stamp.getMonth() + 1)}-${pad(stamp.getDate())} ${pad(stamp.getHours())}:${pad(stamp.getMinutes())}`;
  return el("td", { class: "num", title: `Last built ${ago(stamp.toISOString())}` }, text);
}

function buildCell(r) {
  const cell = sizeCell(r, r.build);
  if (r.online && r.build > 0 && !r.measuring) {
    const button = el("button", { type: "button", class: "link", "aria-label": `Clean build output of ${r.path} on ${r.node}` }, "Clean");
    button.addEventListener("click", () => openClean(r.node, r.path, afterClean));
    cell.append(" ", button);
  }
  return cell;
}

/** The sessions working in a checkout: each links to its
 *  terminal and shows its agent and model (CAT-3). "declared"
 *  and "detected" say where the values come from. */
function agentCell(r) {
  if (!r.sessions.length) return el("td", { class: "muted" }, r.sessionsKnown ? "none" : "unknown");
  return el(
    "td",
    {},
    r.sessions.map((s) => {
      const target = new URLSearchParams({ node: r.node, session: s.name });
      const text = agentText(s.agent) || `no agent (${s.command ?? "unknown command"})`;
      const source = s.agent ? el("span", { class: "muted" }, s.agent.declared ? " declared" : " detected") : null;
      const note = s.agent?.note ? el("span", { class: "muted" }, ` - ${s.agent.note}`) : null;
      return el("div", { class: s.agent ? null : "muted" }, r.online && r.terminals ? el("a", { href: `#/terminal?${target}`, title: `tmux session ${s.name}` }, text) : el("span", { title: `tmux session ${s.name}` }, text), source, note);
    }),
  );
}

/** The cell that opens a terminal in a checkout on its node, or
 *  launches an agent session there (PTY-5). */
function terminalCell(r) {
  if (!r.online) return el("td", {}, el("span", { class: "muted" }, "offline"));
  const target = new URLSearchParams({ node: r.node, path: r.path });
  const launch = el("button", { type: "button", class: "link", "aria-label": `Launch an agent in ${r.path} on ${r.node}` }, "Launch");
  launch.addEventListener("click", () => openLaunch(r.node, r.path));
  return el("td", {}, el("a", { href: `#/terminal?${target}` }, "Terminal"), " ", launch);
}

/** One table row per placement, with the text each column shows. */
export function rows(fleet) {
  const out = [];
  for (const node of fleet.nodes) {
    const placements = node.report?.placements ?? [];
    // A session belongs to the deepest checkout that holds its
    // working directory.
    const owner = (cwd) =>
      placements
        .filter((p) => cwd === p.path || cwd.startsWith(`${p.path}/`))
        .sort((a, b) => b.path.length - a.path.length)[0]?.path;
    const sessions = (node.sessions?.sessions ?? []).filter((s) => s.cwd).map((s) => ({ ...s, owner: owner(s.cwd) }));
    for (const p of placements) {
      const here = sessions.filter((s) => s.owner === p.path);
      const git = p.git;
      const ahead = git && (git.ahead || git.behind) ? ` +${git.ahead ?? 0} -${git.behind ?? 0}` : "";
      const saga = p.saga;
      out.push({
        project: p.project,
        node: node.name,
        online: node.online,
        path: p.path,
        branch: git ? git.branch ?? "(detached)" : "unknown",
        dirty: git ? git.dirty : null,
        gitText: git ? (git.dirty ? "dirty" : "clean") + ahead : "unknown",
        saga: saga ?? null,
        sagaText: saga
          ? `${saga.name} ${String(saga.current_step).padStart(3, "0")}-${saga.step_slug ?? "unknown"} (${saga.step_status ?? "unknown"})`
          : "",
        total: p.usage ? p.usage.total_bytes : null,
        build: p.usage ? p.usage.build_bytes : null,
        // The newest build directory's time; null when none has one.
        built: (p.build_dirs ?? []).map((d) => Date.parse(d.built_at ?? "")).filter((t) => !Number.isNaN(t)).reduce((a, b) => (a === null || b > a ? b : a), null),
        builtKnown: (p.build_dirs ?? []).some((d) => d.built_at),
        buildDirs: (p.build_dirs ?? []).length,
        measuring: Boolean(p.measuring),
        sessions: here,
        sessionsKnown: Boolean(node.sessions),
        terminals: node.sessions?.terminals !== false,
        agentText: here.map((s) => `${agentText(s.agent)} ${s.agent?.provider ?? ""} ${s.agent?.note ?? ""}`.trim()).filter(Boolean).join("; "),
        commit: git?.last_commit ?? "",
        errors: p.errors ?? [],
      });
    }
  }
  return out;
}

/** Apply search text and filters from the view state. */
export function filter(all, state) {
  const words = (state.get("q") ?? "").toLowerCase().split(/\s+/).filter(Boolean);
  const nodes = (state.get("node") ?? "").split(",").filter(Boolean);
  return all.filter((r) => {
    if (nodes.length && !nodes.includes(r.node)) return false;
    if (state.get("dirty") && r.dirty !== true) return false;
    if (state.get("build") && !(r.build > 0)) return false;
    if (state.get("saga") && !r.saga) return false;
    if (state.get("agent") && !r.agentText) return false;
    const text = `${r.project} ${r.node} ${r.path} ${r.branch} ${r.sagaText} ${r.agentText}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

/** Sort by the state's column; unknown values always sort last. */
export function sort(list, state) {
  const column = COLUMNS.find((c) => c.key === state.get("sort")) ?? COLUMNS[0];
  const sign = state.get("dir") === "desc" ? -1 : 1;
  const missing = (v) => v === null || v === undefined || v === "";
  return [...list].sort((a, b) => {
    const x = column.get(a);
    const y = column.get(b);
    if (missing(x) || missing(y)) return missing(x) - missing(y);
    const order = column.num ? x - y : String(x).localeCompare(String(y));
    return sign * order || a.path.localeCompare(b.path);
  });
}

function control(state, rerender, key, label) {
  const box = el("input", { type: "checkbox", checked: state.get(key) === "1" });
  box.addEventListener("change", () => {
    box.checked ? state.set(key, "1") : state.delete(key);
    rerender();
  });
  return el("label", {}, box, label);
}

/** Draw the Projects view into `root`. `refresh` reloads the
 *  fleet; it is called after a cleanup. */
export function render(root, fleet, refresh = () => {}) {
  afterClean = refresh;
  const state = readState();
  const all = rows(fleet);
  const body = el("tbody");
  const summary = el("p", { class: "summary", role: "status" });
  const hosts = el("div");
  const head = el("tr");

  const draw = () => {
    writeState("projects", state);
    const shown = sort(filter(all, state), state);
    const sortKey = state.get("sort") ?? "project";
    head.replaceChildren(
      el("th", { scope: "col", class: "num row-number" }, el("span", { class: "muted" }, "#")),
      el("th", { scope: "col" }, el("span", { class: "muted" }, "Open")),
      ...COLUMNS.map((c) => {
        const active = c.key === sortKey;
        const direction = state.get("dir") === "desc" ? "descending" : "ascending";
        const button = el("button", { type: "button" }, c.label);
        button.addEventListener("click", () => {
          const flip = active && state.get("dir") !== "desc";
          state.set("sort", c.key);
          flip || (!active && c.num) ? state.set("dir", "desc") : state.delete("dir");
          draw();
        });
        return el("th", { scope: "col", class: c.num ? "num" : null, "aria-sort": active ? direction : null }, button);
      }),
    );
    body.replaceChildren(
      ...shown.map((r, at) => el("tr", {}, el("td", { class: "num muted row-number" }, String(at + 1)), terminalCell(r), COLUMNS.map((c) => c.cell(r)))),
    );
    if (!shown.length) {
      body.append(el("tr", {}, el("td", { colspan: COLUMNS.length + 2, class: "empty" }, all.length ? "No checkout matches these filters." : "No checkouts reported yet.")));
    }
    const sum = (key) => shown.reduce((n, r) => n + (r[key] ?? 0), 0);
    const dirty = shown.filter((r) => r.dirty).length;
    summary.textContent =
      `${shown.length} of ${all.length} checkouts (${dirty} with uncommitted changes): ` +
      `${bytes(sum("total"))} on disk, ${bytes(sum("build"))} build output`;
    const built = (list) => ` (${bytes(list.reduce((n, r) => n + (r.build ?? 0), 0))} build output)`;
    hosts.replaceChildren(perHost(shown, all, built));
  };

  const search = el("input", { type: "search", placeholder: "Search project, node, path, branch, saga, agent, model", "aria-label": "Search checkouts", value: state.get("q") ?? "" });
  search.addEventListener("input", () => {
    search.value ? state.set("q", search.value) : state.delete("q");
    draw();
  });

  const chosen = new Set((state.get("node") ?? "").split(",").filter(Boolean));
  const nodeBoxes = fleet.nodes.map((node) => {
    const box = el("input", { type: "checkbox", checked: chosen.has(node.name) });
    box.addEventListener("change", () => {
      box.checked ? chosen.add(node.name) : chosen.delete(node.name);
      chosen.size ? state.set("node", [...chosen].join(",")) : state.delete("node");
      draw();
    });
    return el("label", {}, box, node.name);
  });

  root.replaceChildren(
    el(
      "div",
      { class: "controls" },
      search,
      el("fieldset", {}, el("legend", {}, "Nodes"), nodeBoxes),
      el("fieldset", {}, el("legend", {}, "Only"), control(state, draw, "dirty", "uncommitted changes"), control(state, draw, "build", "has build output"), control(state, draw, "saga", "has a saga"), control(state, draw, "agent", "has an agent")),
    ),
    summary,
    hosts,
    el("div", { class: "table-wrap" }, el("table", {}, el("thead", {}, head), body)),
  );
  draw();
}
