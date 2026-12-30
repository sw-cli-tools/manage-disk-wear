// Status tab of one system (STA-7): every indicator of the node
// in one table, worst first, each with its value, its level,
// the limits it was judged by, when it was measured, and what
// to do about it.

import { el, ago } from "/assets/util.js";
import { mark, actionFor, tally, WORDS } from "/assets/status.js";

// The SVG namespace, from an empty element in index.html: no file
// of this console names another host, even as a name.
const SVG = document.getElementById("svg-ns").namespaceURI;
const [W, H, PAD] = [132, 30, 5];

function shape(tag, attrs) {
  const node = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, value);
  return node;
}

/** A number as a reader wants it: 3 significant digits at most. */
function short(value) {
  return Math.abs(value) >= 100 ? value.toFixed(0) : String(Number(value.toPrecision(3)));
}

/** A small trend line (STA-10): the stored history of one
 *  indicator, scaled to its own range, with its first and last
 *  values said in words. Pointing at it reads out the nearest
 *  day. The line wears the text color; the level is the mark's
 *  job, not the line's. */
export function spark(trend) {
  const points = trend?.points ?? [];
  if (points.length < 2) return el("span", { class: "muted" }, "no history yet");
  const times = points.map((p) => Date.parse(p.at));
  const values = points.map((p) => p.value);
  const [t0, t1] = [times[0], times.at(-1)];
  const [low, high] = [Math.min(...values), Math.max(...values)];
  const x = (t) => PAD + ((t - t0) / Math.max(1, t1 - t0)) * (W - 2 * PAD);
  // A flat history is drawn through the middle.
  const y = (v) => (high === low ? H / 2 : H - PAD - ((v - low) / (high - low)) * (H - 2 * PAD));
  const days = Math.max(1, Math.round((t1 - t0) / 86_400_000));
  // "85% used", but "47 GiB free".
  const unit = trend.unit.startsWith("%") ? trend.unit : ` ${trend.unit}`;
  const summary = `${short(values[0])} to ${short(values.at(-1))}${unit} over ${days} ${days === 1 ? "day" : "days"}`;
  const caption = el("span", { class: "spark-caption muted" }, summary);
  const dot = shape("circle", { r: 4, cx: x(t1), cy: y(values.at(-1)), class: "spark-dot" });
  const svg = shape("svg", { viewBox: `0 0 ${W} ${H}`, width: W, height: H, class: "spark", role: "img", "aria-label": summary });
  svg.append(shape("polyline", { points: points.map((p, i) => `${x(times[i]).toFixed(1)},${y(p.value).toFixed(1)}`).join(" "), class: "spark-line" }), dot);
  const show = (i) => {
    dot.setAttribute("cx", x(times[i]));
    dot.setAttribute("cy", y(values[i]));
  };
  svg.addEventListener("pointermove", (event) => {
    const box = svg.getBoundingClientRect();
    const at = ((event.clientX - box.left) / box.width) * W;
    const i = times.reduce((best, t, k) => (Math.abs(x(t) - at) < Math.abs(x(times[best]) - at) ? k : best), 0);
    show(i);
    caption.textContent = `${new Date(times[i]).toLocaleDateString(undefined, { day: "numeric", month: "short" })}: ${short(values[i])}${unit}`;
  });
  svg.addEventListener("pointerleave", () => {
    show(points.length - 1);
    caption.textContent = summary;
  });
  return el("span", { class: "spark-cell" }, svg, caption);
}

function line(node, indicator, live) {
  // A place to act is offered only where there is something to do.
  const action = live && ["red", "yellow"].includes(indicator.level) ? actionFor(node, indicator) : null;
  return el(
    "tr",
    { class: `level-${indicator.level}` },
    el("td", {}, mark(indicator.level), " ", WORDS[indicator.level]),
    el("td", {}, indicator.label),
    el("td", { class: "mono wrap" }, indicator.subject),
    el("td", { class: "wrap" }, indicator.name ?? ""),
    el("td", { class: "wrap" }, indicator.text),
    el("td", { class: "trend" }, indicator.trend ? spark(indicator.trend) : null),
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
  const rows = [node.reach, ...(node.build ? [node.build] : []), ...all];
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
        el("thead", {}, el("tr", {}, ["Level", "Indicator", "Of", "Name", "Value", "Trend", "Judged by", "Measured", "What to do"].map((h) => el("th", { scope: "col" }, h)))),
        el("tbody", {}, rows.map((i) => line(node.name, i, live))),
      ),
    ),
  );
}
