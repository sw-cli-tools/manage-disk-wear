// Status tab of one system (STA-7): every indicator of the node
// in one table, worst first, each with its value, its level,
// the limits it was judged by, when it was measured, and what
// to do about it.

import { el, ago } from "/assets/util.js";
import { mark, actionFor, tally, WORDS } from "/assets/status.js";

function line(node, indicator, live) {
  // A place to act is offered only where there is something to do.
  const action = live && ["red", "yellow"].includes(indicator.level) ? actionFor(node, indicator) : null;
  return el(
    "tr",
    { class: `level-${indicator.level}` },
    el("td", {}, mark(indicator.level), " ", WORDS[indicator.level]),
    el("td", {}, indicator.label),
    el("td", { class: "mono wrap" }, indicator.subject),
    el("td", { class: "wrap" }, indicator.text),
    el("td", { class: "wrap muted" }, indicator.limits ?? "not judged by a limit"),
    el("td", { class: "muted", title: indicator.measured_at ?? null }, indicator.measured_at ? ago(indicator.measured_at) : "at the node's last scan"),
    el("td", { class: "wrap" }, indicator.advice ?? "", action ? [" ", el("a", { href: action.href }, action.text)] : null),
  );
}

/** The tab strip: the fleet, then each node with its level. */
export function tabs(nodes, current) {
  const tab = (href, name, level, here) =>
    el("a", { href, class: "tab", "aria-current": here ? "page" : null }, level ? [mark(level), " "] : null, name);
  return el(
    "nav",
    { class: "tabs", "aria-label": "Status of" },
    tab("#/status", "Fleet", null, !current),
    nodes.map((n) => tab(`#/status?${new URLSearchParams({ node: n.name })}`, n.name, n.worst, n.name === current)),
  );
}

/** The status of one node as a table. */
export function systemTab(node) {
  const all = node.status?.indicators ?? [];
  const live = node.online;
  // How the hub reaches the node is an indicator of it too.
  const rows = [node.reach, ...all];
  const note = !live && all.length
    ? `Last known levels, from ${ago(node.last_seen)}; the node is offline.`
    : !all.length
      ? (live ? "This node manager serves no status yet: update it to a build with GET /v1/status." : "No status received from this node yet.")
      : null;
  return el(
    "section",
    { class: `system-status ${live ? "" : "stale-node"}`, "aria-label": `${node.name}: ${WORDS[node.worst]}` },
    el("p", { class: "fleet-line" }, mark(node.worst), el("strong", {}, ` ${node.name}: ${WORDS[node.worst]}`), el("span", { class: "muted" }, live ? ` ${tally(node.status ?? {})}` : ` ${node.reach.text}`)),
    note ? el("p", { class: "muted" }, note) : null,
    el(
      "div",
      { class: "table-wrap" },
      el(
        "table",
        { class: "status-table" },
        el("thead", {}, el("tr", {}, ["Level", "Indicator", "Of", "Value", "Judged by", "Measured", "What to do"].map((h) => el("th", { scope: "col" }, h)))),
        el("tbody", {}, rows.map((i) => line(node.name, i, live))),
      ),
    ),
  );
}
