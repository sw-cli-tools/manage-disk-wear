// The header's lookup: type a few letters of a stat or a check
// (swap, wear, free space, uptime, ...), choose it from the list,
// and a dialog shows it across every system. The list holds the
// facts below and every status indicator the hub reports.

import { el, api, bytes } from "/assets/util.js";
import { hostColors, hostSpan } from "/assets/colors.js";
import { mark } from "/assets/status.js";
import { historySection } from "/assets/history.js";

const na = (v, f = (x) => x) => (v === null || v === undefined ? "n/a" : f(v));
const pct = (part, whole) => (whole ? `${Math.round((part * 100) / whole)}%` : "n/a");
const days = (s) => (s === null || s === undefined ? "n/a" : `${Math.floor(s / 86400)}d ${Math.floor((s % 86400) / 3600)}h`);
const real = (fs) => !["tmpfs", "devtmpfs", "devfs", "autofs", "efivarfs"].includes(fs.fs_type);

// What the nodes report, as tables. `key` matches a status
// indicator's id where there is one, so the dialog shows both;
// `words` are other names it is found by.
const FACTS = [
  { key: "swap", label: "Swap allocated and used", words: "paging", columns: ["Allocated", "Used", "Use"],
    rows: (h) => (h.swap_total_bytes ? [[bytes(h.swap_total_bytes), bytes(h.swap_used_bytes ?? 0), pct(h.swap_used_bytes ?? 0, h.swap_total_bytes)]] : [["no swap", "", ""]]) },
  { key: "memory", label: "System RAM and available memory", words: "ram", columns: ["RAM", "Available"],
    rows: (h) => [[na(h.memory_bytes, bytes), na(h.memory_available_bytes, bytes)]] },
  { key: "uptime", label: "Time since boot", words: "up boot", columns: ["Up"], rows: (h) => [[days(h.uptime_seconds)]] },
  { key: "load", label: "Load averages", words: "cpu", columns: ["CPUs", "Load 1 / 5 / 15 min"],
    rows: (h) => [[na(h.cpus), h.load ? h.load.map((l) => l.toFixed(2)).join(" / ") : "n/a"]] },
  { key: "os", label: "Operating system, kernel, CPUs", words: "kernel arch", columns: ["OS", "Arch", "Kernel", "CPUs"],
    rows: (h) => [[h.os, h.arch, na(h.kernel), na(h.cpus)]] },
  { key: "build", label: "fleetctl build and compatibility", words: "version sha commit", columns: ["Build", "Compatibility"],
    rows: (h) => [[na(h.build), na(h.compat)]] },
  { key: "wear-used", label: "SSD wear per drive", words: "wear drives", columns: ["Device", "Model", "Wear", "Spare", "TB written", "Wear / month", "Health"],
    drives: (d) => [d.device, na(d.model), na(d.wear_pct, (w) => `${w}%`), na(d.spare_pct, (s) => `${s}%`), na(d.written_tb, (t) => t.toFixed(2)), na(d.wear_pct_per_month, (w) => `${w.toFixed(2)}%`), na(d.health)] },
  { key: "drive-temperature", label: "Drive temperatures", words: "temp heat", columns: ["Device", "Model", "Temperature"],
    drives: (d) => [d.device, na(d.model), na(d.temperature_c, (t) => `${t} C`)] },
  { key: "free-space", label: "Free space per file system", words: "disk space full", columns: ["Mount", "Type", "Size", "Free", "Free %"],
    filesystems: (f) => [f.mount_point, na(f.fs_type), bytes(f.size_bytes), bytes(f.free_bytes), pct(f.free_bytes, f.size_bytes)] },
  { key: "build-output", label: "Checkouts and build output", words: "projects target checkouts", columns: ["Checkouts", "On disk", "Build output", "Uncommitted", "Last build"],
    report: (ps) => {
      const times = ps.flatMap((p) => (p.build_dirs ?? []).map((d) => d.built_at)).filter(Boolean).sort();
      const last = times.length ? times[times.length - 1].slice(0, 16).replace("T", " ") : "unknown";
      return [[String(ps.length), bytes(ps.reduce((n, p) => n + (p.usage?.total_bytes ?? 0), 0)), bytes(ps.reduce((n, p) => n + (p.usage?.build_bytes ?? 0), 0)), String(ps.filter((p) => p.git?.dirty).length), last]];
    } },
  { key: "gpu-memory", label: "GPUs: VRAM, busy, temperature", words: "vram gpu video", columns: ["GPU", "Memory used", "Memory", "Busy", "Temperature"], gpu: true },
];

let indicators = new Map(); // id -> label, from the last /api/status
let statusAt = 0;
let fleetNow = null;

/** Fill the completion list: the facts, then every status check. */
async function offer(list) {
  if (Date.now() - statusAt > 60000) {
    statusAt = Date.now();
    const answer = await api("/api/status");
    if (answer.ok) {
      indicators = new Map();
      for (const node of answer.data.nodes ?? []) {
        for (const i of [node.reach, node.build, ...(node.status?.indicators ?? [])].filter(Boolean)) indicators.set(i.id, i.label);
      }
    }
  }
  const known = new Set(FACTS.map((f) => f.key));
  const options = [
    ...FACTS.map((f) => el("option", { value: f.key, label: `${f.label} (${f.words})` })),
    ...[...indicators].filter(([id]) => !known.has(id)).map(([id, label]) => el("option", { value: id, label: `${label} (status)` })),
  ].sort((a, b) => a.value.localeCompare(b.value));
  list.replaceChildren(...options);
}

/** The rows of fact `fact` for every node, each starting with its name. */
async function factRows(fact, nodes, colors) {
  const out = [];
  for (const node of nodes) {
    const name = hostSpan(node.name, colors);
    const h = node.facts?.host;
    if (!h && !fact.gpu && !fact.report) {
      out.push([name, "no facts received yet"]);
    } else if (fact.rows) {
      for (const r of fact.rows(h)) out.push([name, ...r]);
    } else if (fact.drives) {
      for (const d of node.facts.drives ?? []) out.push([name, ...fact.drives(d)]);
    } else if (fact.filesystems) {
      for (const f of (node.facts.filesystems ?? []).filter(real)) out.push([name, ...fact.filesystems(f)]);
    } else if (fact.report) {
      for (const r of fact.report(node.report?.placements ?? [])) out.push([name, ...r]);
    } else if (fact.gpu) {
      const answer = node.online ? await api(`/api/gpu/${encodeURIComponent(node.name)}`) : { ok: false, data: { error: "offline" } };
      const gpus = answer.ok ? answer.data.gpus ?? [] : [];
      if (!answer.ok) out.push([name, answer.data?.error ?? `HTTP ${answer.status}`]);
      else if (!gpus.length) out.push([name, "no GPU reported"]);
      for (const g of gpus) out.push([name, `${g.index}: ${g.name}`, na(g.memory_used_bytes, bytes), na(g.memory_total_bytes, bytes), na(g.utilization_percent, (u) => `${u}%`), na(g.temperature_c, (t) => `${t} C`)]);
    }
  }
  return out;
}

function table(columns, rows) {
  return el(
    "table",
    {},
    el("thead", {}, el("tr", {}, ["Node", ...columns].map((c) => el("th", { scope: "col" }, c)))),
    el("tbody", {}, rows.map((r) => el("tr", {}, r.map((cell) => el("td", {}, cell))))),
  );
}

/** Open the dialog for `key`: its facts, then its status lines. */
async function show(key) {
  const fact = FACTS.find((f) => f.key === key);
  const label = fact?.label ?? indicators.get(key);
  if (!label || !fleetNow) return;
  const nodes = fleetNow.nodes;
  const colors = hostColors(nodes.map((n) => n.name));
  const body = el("div", {}, el("p", { class: "muted" }, "Asking\u2026"));
  const dialog = el("dialog", { class: "lookup" }, el("form", { method: "dialog" }, el("h2", {}, label, el("span", { class: "muted" }, ` (${key})`)), body, el("div", { class: "actions" }, el("button", { type: "submit" }, "Close"))));
  dialog.addEventListener("close", () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();
  const parts = [];
  if (fact) parts.push(table(fact.columns, await factRows(fact, nodes, colors)));
  const status = await api("/api/status");
  const lines = [];
  for (const node of status.ok ? status.data.nodes ?? [] : []) {
    for (const i of [node.reach, node.build, ...(node.status?.indicators ?? [])].filter((i) => i && i.id === key)) {
      lines.push([hostSpan(node.name, colors), [i.subject, i.name ? ` (${i.name})` : ""].join(""), el("span", {}, mark(i.level), ` ${i.level}`), i.text]);
    }
  }
  if (lines.length) parts.push(el("h3", {}, "Status"), table(["What", "Level", "Reading"], lines));
  const history = await historySection(key, colors);
  if (history) parts.push(history);
  body.replaceChildren(...(parts.length ? parts : [el("p", { class: "muted" }, "Nothing reported for this yet.")]));
}

/** Wire the header's lookup field. Call with each new fleet view. */
export function lookup(fleet) {
  fleetNow = fleet;
  const input = document.getElementById("lookup");
  if (input.dataset.wired) return;
  input.dataset.wired = "1";
  const list = document.getElementById("lookup-keys");
  input.addEventListener("focus", () => offer(list));
  // Choosing from the list replaces the text; Enter confirms it.
  const open = () => {
    const key = input.value.trim();
    if (FACTS.some((f) => f.key === key) || indicators.has(key)) {
      show(key);
      input.value = "";
      input.blur();
    }
  };
  input.addEventListener("input", (e) => e.inputType === "insertReplacementText" || !e.inputType ? open() : null);
  input.addEventListener("change", open);
}
