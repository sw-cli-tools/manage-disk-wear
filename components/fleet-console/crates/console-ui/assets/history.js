// History graphs for the lookup dialog (HIS-1): the recorded
// points of one metric, one line per node and subject in the
// node's color, each held flat from its last point to now. The
// hub writes a point only when a value moved, so a flat stretch
// is a value that stayed put.

import { el, api } from "/assets/util.js";

// The SVG namespace, as the browser's own parser names it.
const SVG = new DOMParser().parseFromString("<svg></svg>", "text/html").body.firstChild.namespaceURI;
const W = 640;
const H = 170;
const PAD = { left: 48, right: 8, top: 8, bottom: 20 };

// Lookup key -> what to draw. `scale` turns a stored value into
// what is shown; `share` shows it as a percent of the line's
// total instead.
const GRAPHS = {
  "free-space": [{ metric: "free_space", title: "Free space, % of the file system", share: true, suffix: "%" }],
  swap: [{ metric: "swap_used.max", title: "Swap in use, daily peak, % of swap", share: true, suffix: "%" }],
  memory: [{ metric: "memory_used.max", title: "Memory in use, daily peak, % of RAM", share: true, suffix: "%" }],
  load: [{ metric: "load.max", title: "Load (1 min), daily peak", scale: 0.01, suffix: "" }],
  "wear-used": [
    { metric: "wear_used", title: "SSD wear used", scale: 0.1, suffix: "%" },
    { metric: "data_written", title: "Data written, GB", scale: 1, suffix: " GB", rate: true },
  ],
  "drive-temperature": [{ metric: "drive_temperature.max", title: "Drive temperature, daily peak", scale: 0.1, suffix: " C" }],
  "build-output": [{ metric: "build_output", title: "Build output, GiB", scale: 1 / 1024, suffix: " GiB" }],
};

function svg(tag, attrs, ...children) {
  const node = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
  node.append(...children);
  return node;
}

/** One graph: step lines from `series` (as the hub sends them). */
function chart(graph, series, now, colors) {
  const shown = (s, v) => (graph.share ? (s.total ? (100 * v) / s.total : null) : v * graph.scale);
  const lines = series.map((s) => ({ s, pts: s.points.map(([t, v]) => [t, shown(s, v)]).filter((p) => p[1] !== null) })).filter((l) => l.pts.length);
  if (!lines.length) return null;
  const t0 = Math.min(...lines.map((l) => l.pts[0][0]));
  const span = Math.max(now - t0, 3600);
  const values = lines.flatMap((l) => l.pts.map((p) => p[1]));
  const top = graph.share ? 100 : Math.max(...values) * 1.1 || 1;
  const bottom = graph.share ? 0 : Math.min(0, ...values);
  const x = (t) => PAD.left + ((t - t0) / span) * (W - PAD.left - PAD.right);
  const y = (v) => PAD.top + (1 - (v - bottom) / (top - bottom || 1)) * (H - PAD.top - PAD.bottom);
  const seen = new Map();
  const paths = lines.map(({ s, pts }) => {
    const n = seen.get(s.node) ?? 0;
    seen.set(s.node, n + 1);
    let d = `M${x(pts[0][0]).toFixed(1)},${y(pts[0][1]).toFixed(1)}`;
    for (const [t, v] of pts.slice(1)) d += `H${x(t).toFixed(1)}V${y(v).toFixed(1)}`;
    d += `H${x(now).toFixed(1)}`;
    const attrs = { d, fill: "none", stroke: colors.get(s.node) ?? "#999", "stroke-width": 2 };
    if (n) attrs["stroke-dasharray"] = n === 1 ? "6 3" : "2 3";
    return svg("path", attrs, svg("title", {}, `${s.node} ${s.subject}`.trim()));
  });
  const day = (t) => new Date(t * 1000).toISOString().slice(0, 10);
  const fmt = (v) => `${v >= 100 ? Math.round(v) : v.toFixed(1)}${graph.suffix}`;
  const text = (xx, yy, s, anchor = "start") => svg("text", { x: xx, y: yy, "text-anchor": anchor, class: "axis" }, s);
  const frame = svg("svg", { viewBox: `0 0 ${W} ${H}`, class: "history", role: "img" },
    svg("line", { x1: PAD.left, y1: y(bottom), x2: W - PAD.right, y2: y(bottom), class: "grid" }),
    svg("line", { x1: PAD.left, y1: y(top), x2: W - PAD.right, y2: y(top), class: "grid" }),
    text(PAD.left - 4, y(top) + 4, fmt(top), "end"), text(PAD.left - 4, y(bottom), fmt(bottom), "end"),
    text(PAD.left, H - 4, day(t0)), text(W - PAD.right, H - 4, "now", "end"), ...paths);
  const legend = lines.map(({ s, pts }) => {
    const notes = [fmt(pts[pts.length - 1][1])];
    if (s.full_in_days !== undefined) notes.push(`full in about ${Math.round(s.full_in_days)} days at the last 30 days' rate`);
    if (graph.rate && s.per_day !== undefined) notes.push(`${s.per_day.toFixed(1)} GB a day`);
    return el("li", {}, el("span", { style: { color: colors.get(s.node) ?? "" } }, s.node), s.subject ? ` ${s.subject}` : "", `: ${notes.join(", ")}`);
  });
  return el("div", { class: "history" }, el("h4", {}, graph.title), frame, el("ul", { class: "legend" }, legend));
}

/** The History part of the dialog for lookup `key`, or null when
 *  nothing is recorded for it (or the hub keeps no history). */
export async function historySection(key, colors) {
  const graphs = GRAPHS[key];
  if (!graphs) return null;
  const parts = [];
  for (const graph of graphs) {
    const answer = await api(`/api/history?metric=${encodeURIComponent(graph.metric)}&days=90`);
    if (!answer.ok) continue;
    const drawn = chart(graph, answer.data.series ?? [], answer.data.now, colors);
    if (drawn) parts.push(drawn);
  }
  if (!parts.length) return null;
  return el("div", {}, el("h3", {}, "History"), el("p", { class: "muted" }, "Last 90 days. A point is recorded only when the value moved, so a flat line held steady."), ...parts);
}
