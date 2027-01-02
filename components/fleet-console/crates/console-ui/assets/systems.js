// Systems view: one card per node with its host header, file
// systems, and drive wear (SYS-1..3). A node that is not answering
// shows its last known data, marked offline with its age.

import { el, bytes, ago, api } from "/assets/util.js";

// Each node's update as last seen, kept across the view's redraws.
const updates = new Map();

/** An update report (`GET /api/update/<node>`) for a person. */
function describe(r) {
  const end = {
    running: "updating\u2026",
    updated: `updated ${r.old ?? "?"} to ${r.new ?? "?"}; the node restarts itself`,
    current: `already current: ${r.new ?? ""}`,
    failed: `not updated: ${r.error ?? "unknown"}`,
  }[r.outcome] ?? String(r.outcome);
  const steps = (r.steps ?? []).join("; ");
  return steps ? `${end} (${steps})` : end;
}

/** Show node `name`'s update state in its card, if drawn. */
function paint(name) {
  const line = document.getElementById(`update-${name}`);
  const shown = updates.get(name);
  if (!line || !shown) return;
  line.querySelector("button").disabled = shown.busy;
  line.querySelector("span").textContent = ` ${shown.text}`;
}

/** Start node `name`'s update, then follow it until it ends. */
async function startUpdate(name) {
  const set = (busy, text) => {
    updates.set(name, { busy, text });
    paint(name);
  };
  set(true, "asking the node\u2026");
  const started = await api(`/api/update/${encodeURIComponent(name)}`, {});
  if (!started.ok) return set(false, started.data?.error ?? `refused: HTTP ${started.status}`);
  // A build takes minutes; a node that updated restarts and is gone briefly.
  for (let i = 0; i < 400; i += 1) {
    await new Promise((done) => setTimeout(done, 3000));
    const now = await api(`/api/update/${encodeURIComponent(name)}`);
    if (!now.ok || !now.data?.outcome) {
      set(true, "waiting for the node (it may be restarting)\u2026");
      continue;
    }
    set(now.data.outcome === "running", describe(now.data));
    if (now.data.outcome !== "running") return;
  }
  set(false, "no answer for 20 minutes; see the node");
}

/** The Update button of a node's card, with the state of its update. */
function updateLine(node) {
  const shown = updates.get(node.name);
  const title = "Pull, build and stage the latest commit on this node; it restarts itself after (needs [update] remote = true on the node)";
  return el(
    "p",
    { class: "update-line", id: `update-${node.name}` },
    el("button", { type: "button", title, disabled: Boolean(shown?.busy), onclick: () => startUpdate(node.name) }, "Update"),
    el("span", { class: "muted" }, shown ? ` ${shown.text}` : ""),
  );
}

// Shown where a drive or file system has no name of its own.
const NO_LABEL = "*no-label*";

function meter(used, free) {
  const percent = used + free > 0 ? Math.round((used * 100) / (used + free)) : 0;
  const level = percent >= 93 ? "bad" : percent >= 85 ? "warn" : "";
  return [el("span", { class: `meter ${level}`, "aria-hidden": "true" }, el("span", { style: { width: `${percent}%` } })), `${percent}%`];
}

function table(headings, numeric, lines) {
  return el(
    "div",
    { class: "table-wrap" },
    el(
      "table",
      {},
      el("thead", {}, el("tr", {}, headings.map((h, i) => el("th", { scope: "col", class: numeric.includes(i) ? "num" : null }, h)))),
      el("tbody", {}, lines.map((cells) => el("tr", {}, cells.map((c, i) => el("td", { class: numeric.includes(i) ? "num" : i === 0 ? "mono" : null }, c))))),
    ),
  );
}

function hostLine(facts) {
  if (!facts) return "No system facts received yet.";
  const h = facts.host;
  const up = h.uptime_seconds === undefined || h.uptime_seconds === null ? "unknown" : `${Math.floor(h.uptime_seconds / 86400)}d ${Math.floor((h.uptime_seconds % 86400) / 3600)}h`;
  // Swap writes to the drive: how much is allocated and how much is in use.
  const swap = h.swap_total_bytes === undefined || h.swap_total_bytes === null ? "swap unknown" : h.swap_total_bytes === 0 ? "no swap" : `swap ${bytes(h.swap_used_bytes ?? 0)} used of ${bytes(h.swap_total_bytes)}`;
  return `${h.os} ${h.arch}, kernel ${h.kernel ?? "unknown"}, ${h.cpus ?? "unknown"} CPUs, ${h.memory_bytes ? bytes(h.memory_bytes) : "unknown"} RAM, ${swap}, up ${up}`;
}

function card(node) {
  const facts = node.facts;
  const placements = node.report?.placements ?? [];
  const build = placements.reduce((n, p) => n + (p.usage?.build_bytes ?? 0), 0);
  const total = placements.reduce((n, p) => n + (p.usage?.total_bytes ?? 0), 0);
  const badge = node.online
    ? el("span", { class: "tag ok" }, "online")
    : el("span", { class: "tag warn" }, node.last_seen ? `offline, last seen ${ago(node.last_seen)}` : "offline, never seen");
  const problems = [...(facts?.problems ?? []), ...(node.report?.problems ?? [])];
  const na = (v, f = (x) => x) => (v === null || v === undefined ? "n/a" : f(v));

  return el(
    "section",
    { class: `node ${node.online ? "" : "offline"}`, "aria-label": node.name },
    el("header", {}, el("h2", {}, node.name), facts?.role ? el("span", { class: "tag" }, facts.role) : null, badge, el("span", { class: "muted mono" }, node.url), el("span", { class: "muted mono", title: "The fleetctl build this node manager runs" }, facts?.host?.build ? `build ${facts.host.build}, compatibility ${facts.host.compat ?? "not reported"}` : "build unknown")),
    node.error ? el("p", { class: "error" }, node.error) : null,
    node.online ? updateLine(node) : null,
    el("p", {}, hostLine(facts)),
    el("p", {}, el("a", { href: `#/projects?node=${encodeURIComponent(node.name)}` }, `${placements.length} ${placements.length === 1 ? "checkout" : "checkouts"}`), `: ${bytes(total)} on disk, ${bytes(build)} build output`),
    el("h3", {}, "File systems"),
    facts?.filesystems?.length
      ? table(
          ["Mount", "Label", "Type", "Size", "Used", "Free", "Use"],
          [3, 4, 5],
          facts.filesystems.map((f) => [f.mount_point, f.label ?? NO_LABEL, f.fs_type ?? "unknown", bytes(f.size_bytes), bytes(f.used_bytes), bytes(f.free_bytes), meter(f.used_bytes, f.free_bytes)]),
        )
      : el("p", { class: "muted" }, "None reported."),
    el("h3", {}, "Drive wear"),
    facts?.drives?.length
      ? table(
          ["Device", "Label", "Model", "Wear", "Spare", "TB written", "Temp", "Health", "As of"],
          [3, 4, 5, 6],
          facts.drives.map((d) => [
            d.device,
            d.labels?.length ? d.labels.join(", ") : NO_LABEL,
            na(d.model),
            na(d.wear_pct, (w) => `${w}%`),
            na(d.spare_pct, (s) => `${s}%${d.spare_threshold_pct === undefined ? "" : ` (min ${d.spare_threshold_pct}%)`}`),
            na(d.written_tb, (t) => t.toFixed(2)),
            na(d.temperature_c, (t) => `${t} C`),
            na(d.health),
            ago(d.collected_at),
          ]),
        )
      : el("p", { class: "muted" }, "No stored wear snapshots for this node."),
    problems.length ? [el("h3", {}, "Problems"), el("ul", {}, problems.map((p) => el("li", { class: "error" }, p)))] : null,
  );
}

/** Draw the Systems view into `root`. */
export function render(root, fleet) {
  const online = fleet.nodes.filter((n) => n.online).length;
  root.replaceChildren(
    el("p", { class: "summary", role: "status" }, `${fleet.nodes.length} nodes, ${online} online. Hub: ${fleet.hub}.`),
    fleet.nodes.length ? el("div", { class: "nodes" }, fleet.nodes.map(card)) : el("p", { class: "empty" }, "This hub has no nodes configured. Add [[hub.nodes]] entries to its config/node.toml."),
  );
}
