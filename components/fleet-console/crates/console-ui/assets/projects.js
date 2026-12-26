// Projects view: every placement in the fleet in one table, with
// search, sort, and filters. The view state lives in the URL hash
// so a filtered view can be bookmarked (PRJ-1..4).

import { el, bytes, day, readState, writeState } from "/assets/util.js";

const COLUMNS = [
  { key: "project", label: "Project", get: (r) => r.project, cell: (r) => el("td", {}, r.project) },
  { key: "node", label: "Node", get: (r) => r.node, cell: (r) => el("td", {}, r.node, r.online ? null : [" ", el("span", { class: "tag warn" }, "offline")]) },
  { key: "total", label: "Total", get: (r) => r.total, num: true, cell: (r) => el("td", { class: "num" }, bytes(r.total)) },
  { key: "build", label: "Build", get: (r) => r.build, num: true, cell: (r) => el("td", { class: "num" }, bytes(r.build)) },
  { key: "git", label: "Git", get: (r) => r.gitText, cell: (r) => el("td", {}, el("span", { class: `tag ${r.dirty ? "warn" : r.dirty === false ? "ok" : ""}` }, r.gitText)) },
  { key: "branch", label: "Branch", get: (r) => r.branch, cell: (r) => el("td", { class: "mono" }, r.branch) },
  { key: "saga", label: "Saga / step", get: (r) => r.sagaText, cell: (r) => el("td", {}, r.sagaText || el("span", { class: "muted" }, "none")) },
  { key: "commit", label: "Last commit", get: (r) => r.commit, cell: (r) => el("td", { class: r.commit ? null : "muted" }, day(r.commit)) },
  { key: "path", label: "Path", get: (r) => r.path, cell: (r) => el("td", { class: "path" }, r.path) },
];

/** The cell that opens a terminal in a checkout on its node. */
function terminalCell(r) {
  const target = new URLSearchParams({ node: r.node, path: r.path });
  return el("td", {}, r.online ? el("a", { href: `#/terminal?${target}` }, "Terminal") : el("span", { class: "muted" }, "offline"));
}

/** One table row per placement, with the text each column shows. */
export function rows(fleet) {
  const out = [];
  for (const node of fleet.nodes) {
    for (const p of node.report?.placements ?? []) {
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
    const text = `${r.project} ${r.node} ${r.path} ${r.branch} ${r.sagaText}`.toLowerCase();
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

/** Draw the Projects view into `root`. */
export function render(root, fleet) {
  const state = readState();
  const all = rows(fleet);
  const body = el("tbody");
  const summary = el("p", { class: "summary", role: "status" });
  const head = el("tr");

  const draw = () => {
    writeState("projects", state);
    const shown = sort(filter(all, state), state);
    const sortKey = state.get("sort") ?? "project";
    head.replaceChildren(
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
      ...shown.map((r) => el("tr", {}, terminalCell(r), COLUMNS.map((c) => c.cell(r)))),
    );
    if (!shown.length) {
      body.append(el("tr", {}, el("td", { colspan: COLUMNS.length + 1, class: "empty" }, all.length ? "No checkout matches these filters." : "No checkouts reported yet.")));
    }
    const sum = (key) => shown.reduce((n, r) => n + (r[key] ?? 0), 0);
    const dirty = shown.filter((r) => r.dirty).length;
    summary.textContent =
      `${shown.length} of ${all.length} checkouts (${dirty} with uncommitted changes): ` +
      `${bytes(sum("total"))} on disk, ${bytes(sum("build"))} build output`;
  };

  const search = el("input", { type: "search", placeholder: "Search project, node, path, branch, saga", "aria-label": "Search checkouts", value: state.get("q") ?? "" });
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
      el("fieldset", {}, el("legend", {}, "Only"), control(state, draw, "dirty", "uncommitted changes"), control(state, draw, "build", "has build output"), control(state, draw, "saga", "has a saga")),
    ),
    summary,
    el("div", { class: "table-wrap" }, el("table", {}, el("thead", {}, head), body)),
  );
  draw();
}
