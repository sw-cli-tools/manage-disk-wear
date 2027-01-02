// Models view: the models downloaded on every node in one table
// (LLM-1, LLM-2), each node's GPUs (GPU-1), and its model
// servers (servers.js). Inventories are
// asked once per node and kept until "Rescan"; GPU numbers are
// asked again every few seconds while this view is shown.

import { el, bytes, day, api, readState, writeState } from "/assets/util.js";
import { pollServers, drawServers } from "/assets/servers.js";
import { perHost } from "/assets/colors.js";

const GPU_POLL_MS = 5_000;
const COLUMNS = [
  { key: "name", label: "Model", get: (r) => r.name, cell: (r) => el("td", {}, r.name) },
  { key: "node", label: "Node", get: (r) => r.node, cell: (r) => el("td", {}, r.node) },
  { key: "kind", label: "Kind", get: (r) => r.kind, cell: (r) => el("td", { class: r.kind === "unknown" ? "muted" : null }, r.kind) },
  { key: "format", label: "Format", get: (r) => r.format, cell: (r) => el("td", { class: r.format === "unknown" ? "muted" : null }, r.format) },
  { key: "bytes", label: "Size", get: (r) => r.bytes, num: true, cell: (r) => el("td", { class: "num" }, bytes(r.bytes)) },
  { key: "modified", label: "Modified", get: (r) => r.modified ?? "", cell: (r) => el("td", { class: r.modified ? null : "muted" }, day(r.modified)) },
  { key: "path", label: "Path", get: (r) => r.path, cell: (r) => el("td", { class: "path" }, r.path) },
];

/** Node name -> { inventory, error, loading } and { facts, error }. */
const inventories = new Map();
const gpus = new Map();
let nodes = [];
let timer = null;
let drawTable = () => {};
let drawGpus = () => {};
let drawServerBox = () => {};

async function loadInventory(name, refresh = false) {
  inventories.set(name, { ...(inventories.get(name) ?? {}), loading: true });
  drawTable();
  let entry;
  try {
    const answer = await api(`/api/models/${encodeURIComponent(name)}${refresh ? "?refresh=1" : ""}`);
    entry = answer.ok ? { inventory: answer.data } : { error: answer.data?.error ?? `HTTP ${answer.status}` };
  } catch (error) {
    entry = { error: error.message };
  }
  inventories.set(name, entry);
  drawTable();
}

async function pollGpus() {
  if (document.hidden) return;
  await Promise.all(
    nodes.filter((n) => n.online).map(async (node) => {
      try {
        const answer = await api(`/api/gpu/${encodeURIComponent(node.name)}`);
        gpus.set(node.name, answer.ok ? { facts: answer.data } : { error: answer.data?.error ?? `HTTP ${answer.status}` });
      } catch (error) {
        gpus.set(node.name, { error: error.message });
      }
    }),
  );
  drawGpus();
}

/** GPU numbers and server states, asked together. */
async function poll() {
  if (document.hidden) return;
  await Promise.all([pollGpus(), pollServers(nodes).then(() => drawServerBox())]);
}

/** One table row per model on every node that answered. */
export function rows(byNode) {
  const out = [];
  for (const [node, entry] of byNode) {
    for (const m of entry.inventory?.models ?? []) out.push({ ...m, node });
  }
  return out;
}

/** Apply search text, node and kind filters from the view state. */
export function filter(all, state) {
  const words = (state.get("q") ?? "").toLowerCase().split(/\s+/).filter(Boolean);
  const chosen = (state.get("node") ?? "").split(",").filter(Boolean);
  const kind = state.get("kind") ?? "";
  return all.filter((r) => {
    if (chosen.length && !chosen.includes(r.node)) return false;
    if (kind && r.kind !== kind) return false;
    const text = `${r.name} ${r.node} ${r.kind} ${r.format} ${r.path}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

/** Sort by the state's column; largest first by default. */
export function sort(list, state) {
  const column = COLUMNS.find((c) => c.key === (state.get("sort") ?? "bytes"));
  const sign = (state.get("dir") ?? (column.num ? "desc" : "asc")) === "desc" ? -1 : 1;
  return [...list].sort((a, b) => {
    const x = column.get(a);
    const y = column.get(b);
    if (x === "" || y === "") return (x === "") - (y === "");
    const order = column.num ? x - y : String(x).localeCompare(String(y));
    return sign * order || a.path.localeCompare(b.path) || a.node.localeCompare(b.node);
  });
}

/** What to say about a node whose models are not in the table. */
function note(node) {
  const entry = inventories.get(node.name);
  if (!node.online) return `${node.name}: offline`;
  if (!entry || entry.loading) return `${node.name}: reading the model inventory...`;
  if (entry.error) return `${node.name}: ${entry.error}`;
  if (!entry.inventory.configured) return `${node.name}: no models configuration. Set [models] config in its node configuration (see config/models.toml).`;
  const problems = entry.inventory.problems ?? [];
  return problems.length ? `${node.name}: ${problems.join("; ")}` : null;
}

/** A labeled bar. Only a nearly full one is colored: a busy GPU
 *  is not a warning, memory about to run out is. */
function bar(label, percent, text, limits = false) {
  const level = !limits ? "" : percent >= 95 ? "bad" : percent >= 85 ? "warn" : "";
  const meter = el("span", { class: `meter ${level}`, role: "img", "aria-label": `${label} ${Math.round(percent)}%` }, el("span", { style: { width: `${Math.min(100, percent)}%` } }));
  return el("div", { class: "gpu-line" }, el("span", { class: "muted" }, label), meter, el("span", { class: "num" }, text));
}

function gpuCard(node) {
  const entry = gpus.get(node.name);
  const facts = entry?.facts;
  const body = [];
  if (!node.online) body.push(el("p", { class: "muted" }, "Offline."));
  else if (!entry) body.push(el("p", { class: "muted" }, "Asking..."));
  else if (entry.error) body.push(el("p", { class: "error" }, entry.error));
  else if (facts.unavailable) body.push(el("p", { class: "muted" }, `No GPU telemetry: ${facts.unavailable}`));
  else if (!facts.gpus.length) body.push(el("p", { class: "muted" }, "No GPUs reported."));
  for (const gpu of facts?.gpus ?? []) {
    const na = (value, show) => (value === null || value === undefined ? "n/a" : show(value));
    const used = gpu.memory_used_bytes;
    const total = gpu.memory_total_bytes;
    body.push(
      el("h3", {}, `GPU ${gpu.index}: ${gpu.name}`),
      gpu.utilization_percent === undefined ? el("div", { class: "gpu-line" }, el("span", { class: "muted" }, "Busy"), el("span", { class: "muted" }, "n/a")) : bar("Busy", gpu.utilization_percent, `${gpu.utilization_percent}%`),
      used === undefined || !total ? el("div", { class: "gpu-line" }, el("span", { class: "muted" }, "Memory"), el("span", { class: "muted" }, "n/a")) : bar("Memory", (used * 100) / total, `${bytes(used)} of ${bytes(total)}`, true),
      el("p", {}, `${na(gpu.temperature_c, (v) => `${v} C`)}, ${na(gpu.power_watts, (v) => `${Math.round(v)} W`)}`, gpu.unsupported?.length ? el("span", { class: "muted" }, ` (not reported: ${gpu.unsupported.join(", ")})`) : null),
      gpu.processes?.length
        ? el("ul", { class: "gpu-procs" }, gpu.processes.map((p) => el("li", {}, el("span", { class: "num" }, p.memory_bytes !== undefined ? bytes(p.memory_bytes) : p.busy_percent !== undefined ? `${p.busy_percent.toFixed(1)}% busy` : "n/a"), el("span", { class: "mono" }, `${p.name} (pid ${p.pid})${p.model ? ` -- ${p.model}` : ""}`))))
        : el("p", { class: "muted" }, facts.source === "macmon" ? "No process used the GPU during the sample." : "No processes on this GPU."),
    );
  }
  for (const problem of facts?.problems ?? []) body.push(el("p", { class: "error" }, problem));
  return el("section", { class: `node ${node.online ? "" : "offline"}`, "aria-label": `GPUs of ${node.name}` }, el("header", {}, el("h2", {}, node.name), facts?.source ? el("span", { class: "tag" }, facts.source) : null), body);
}

/** Stop asking for GPU numbers; called when the view is left. */
export function leave() {
  clearInterval(timer);
  timer = null;
}

/** Draw the Models view into `root`. */
export function render(root, fleet) {
  nodes = fleet.nodes;
  const state = readState();
  const body = el("tbody");
  const head = el("tr");
  const summary = el("p", { class: "summary", role: "status" });
  const hosts = el("div");
  const notes = el("ul", { class: "notes" });
  const gpuBox = el("div", { class: "gpus" });
  const serverBox = el("div", { class: "servers" });
  drawServerBox = () => drawServers(serverBox, fleet);
  const kinds = el("select", { "aria-label": "Kind" });

  drawGpus = () => gpuBox.replaceChildren(...nodes.map(gpuCard));
  drawTable = () => {
    writeState("models", state);
    const all = rows(inventories);
    const shown = sort(filter(all, state), state);
    const sortKey = state.get("sort") ?? "bytes";
    const direction = (state.get("dir") ?? (COLUMNS.find((c) => c.key === sortKey).num ? "desc" : "asc")) === "desc" ? "descending" : "ascending";
    head.replaceChildren(
      el("th", { scope: "col", class: "num row-number" }, el("span", { class: "muted" }, "#")),
      ...COLUMNS.map((c) => {
        const active = c.key === sortKey;
        const button = el("button", { type: "button" }, c.label);
        button.addEventListener("click", () => {
          state.set("sort", c.key);
          state.set("dir", active ? (direction === "descending" ? "asc" : "desc") : c.num ? "desc" : "asc");
          drawTable();
        });
        return el("th", { scope: "col", class: c.num ? "num" : null, "aria-sort": active ? direction : null }, button);
      }),
    );
    body.replaceChildren(...shown.map((r, at) => el("tr", {}, el("td", { class: "num muted row-number" }, String(at + 1)), COLUMNS.map((c) => c.cell(r)))));
    if (!shown.length) body.append(el("tr", {}, el("td", { colspan: COLUMNS.length + 1, class: "empty" }, all.length ? "No model matches these filters." : "No models reported yet.")));
    const present = [...new Set(all.map((r) => r.kind))].sort();
    const chosenKind = state.get("kind") ?? "";
    kinds.replaceChildren(el("option", { value: "" }, "any kind"), ...present.map((k) => el("option", { value: k, selected: k === chosenKind }, k)));
    summary.textContent = `${shown.length} of ${all.length} models: ${bytes(shown.reduce((n, r) => n + r.bytes, 0))}`;
    hosts.replaceChildren(perHost(shown, all, (list) => ` (${bytes(list.reduce((n, r) => n + r.bytes, 0))})`));
    notes.replaceChildren(...nodes.map(note).filter(Boolean).map((text) => el("li", {}, text)));
  };

  const search = el("input", { type: "search", placeholder: "Search model, node, kind, format, path", "aria-label": "Search models", value: state.get("q") ?? "" });
  search.addEventListener("input", () => {
    search.value ? state.set("q", search.value) : state.delete("q");
    drawTable();
  });
  kinds.addEventListener("change", () => {
    kinds.value ? state.set("kind", kinds.value) : state.delete("kind");
    drawTable();
  });
  const chosen = new Set((state.get("node") ?? "").split(",").filter(Boolean));
  const nodeBoxes = nodes.map((node) => {
    const box = el("input", { type: "checkbox", checked: chosen.has(node.name) });
    box.addEventListener("change", () => {
      box.checked ? chosen.add(node.name) : chosen.delete(node.name);
      chosen.size ? state.set("node", [...chosen].join(",")) : state.delete("node");
      drawTable();
    });
    return el("label", {}, box, node.name);
  });
  const rescan = el("button", { type: "button" }, "Rescan models");
  rescan.addEventListener("click", () => nodes.filter((n) => n.online).forEach((n) => loadInventory(n.name, true)));

  root.replaceChildren(
    el("h2", { class: "section" }, "GPUs"),
    gpuBox,
    el("h2", { class: "section" }, "Model servers"),
    serverBox,
    el("h2", { class: "section" }, "Downloaded models"),
    el("div", { class: "controls" }, search, el("fieldset", {}, el("legend", {}, "Nodes"), nodeBoxes), kinds, rescan),
    summary,
    hosts,
    notes,
    el("div", { class: "table-wrap" }, el("table", {}, el("thead", {}, head), body)),
  );
  drawGpus();
  drawServerBox();
  drawTable();
  for (const node of nodes) if (node.online && !inventories.has(node.name)) loadInventory(node.name);
  if (!timer) {
    timer = setInterval(poll, GPU_POLL_MS);
    poll();
  }
}
