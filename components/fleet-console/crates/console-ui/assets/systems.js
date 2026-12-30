// Systems view: one card per node with its host header, file
// systems, and drive wear (SYS-1..3). A node that is not answering
// shows its last known data, marked offline with its age.

import { el, bytes, ago } from "/assets/util.js";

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
  return `${h.os} ${h.arch}, kernel ${h.kernel ?? "unknown"}, ${h.cpus ?? "unknown"} CPUs, ${h.memory_bytes ? bytes(h.memory_bytes) : "unknown"} RAM, up ${up}`;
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
    el("header", {}, el("h2", {}, node.name), facts?.role ? el("span", { class: "tag" }, facts.role) : null, badge, el("span", { class: "muted mono" }, node.url), el("span", { class: "muted mono", title: "The fleetctl build this node manager runs" }, facts?.host?.build ? `build ${facts.host.build}` : "build unknown")),
    node.error ? el("p", { class: "error" }, node.error) : null,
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
