// Status view (STA-6, STA-9, STA-11): the whole fleet on one
// page. One card per node, worst first; each indicator is a
// measured value with a level. A level is never color alone: it
// is a shape and a word too. An offline node shows its last
// known levels, set apart and not counted.

import { el, ago, api, readState } from "/assets/util.js";
import { tabs, systemTab } from "/assets/status-node.js";

const LEVELS = ["red", "yellow", "gray", "green"];
export const WORDS = { red: "Action needed", yellow: "Attention", green: "OK", gray: "Unknown" };
// Groups a reader has opened or closed, kept across redraws.
const toggled = new Map();
let drawn = 0;

/** The shape of a level, with its word for screen readers. */
export function mark(level) {
  return el("span", { class: `mark ${level}`, role: "img", "aria-label": WORDS[level] ?? level });
}

/** Where to go to act on an indicator of `node`, if anywhere. */
export function actionFor(node, indicator) {
  const projects = `#/projects?${new URLSearchParams({ node, sort: "build", dir: "desc", build: "1" })}`;
  if (["free-space", "build-output"].includes(indicator.id)) return { href: projects, text: "Projects with build output, largest first" };
  if (["wear-rate", "time-left"].includes(indicator.id)) return { href: projects, text: "Projects on this node by build output" };
  if (["wear-used", "spare", "drive-health", "snapshot-age", "drive-age", "power-on-hours", "bad-sectors", "unexpected", "drive-temperature"].includes(indicator.id)) return { href: "#/systems", text: "Drives in the Systems view" };
  if (["gpu-memory", "gpu-temperature", "model-server"].includes(indicator.id)) return { href: "#/models", text: "GPUs and model servers in the Models view" };
  if (["memory", "swap", "load"].includes(indicator.id)) return { href: `#/terminal?${new URLSearchParams({ node })}`, text: "Open a terminal on this node" };
  return null;
}

/** The counts of a status as "2 action needed, 1 attention, ...". */
export function tally(s) {
  return LEVELS.filter((level) => s[level] > 0).map((level) => `${s[level]} ${WORDS[level].toLowerCase()}`).join(", ") || "nothing measured";
}

function row(node, indicator, detailed) {
  const action = detailed ? actionFor(node, indicator) : null;
  const judged = [indicator.limits ? `Judged by: ${indicator.limits}.` : null, indicator.measured_at ? `Measured ${ago(indicator.measured_at)}.` : null].filter(Boolean).join(" ");
  return el(
    "li",
    { class: "indicator", title: judged || null },
    mark(indicator.level),
    el("span", { class: "what" }, el("strong", {}, indicator.label), " ", el("span", { class: "mono" }, indicator.subject)),
    el("span", { class: "value" }, indicator.text),
    detailed && indicator.advice ? el("span", { class: "advice" }, indicator.advice, action ? [" ", el("a", { href: action.href }, action.text)] : null) : null,
  );
}

function group(node, level, indicators, stale) {
  if (!indicators.length) return null;
  const key = `${node}/${level}`;
  // Action and attention start open; the long OK list starts shut.
  const open = toggled.get(key) ?? (level === "red" || level === "yellow");
  const details = el(
    "details",
    { class: `group ${level}`, open },
    el("summary", {}, mark(level), ` ${WORDS[level]} (${indicators.length})`),
    el("ul", {}, indicators.map((i) => row(node, i, !stale && (level === "red" || level === "yellow")))),
  );
  details.addEventListener("toggle", () => toggled.set(key, details.open));
  return details;
}

function card(node) {
  const all = node.status?.indicators ?? [];
  const stale = !node.online;
  const by = (level) => all.filter((i) => i.level === level);
  const reachRow = node.reach.level === "green" ? null : el("ul", {}, row(node.name, node.reach, true));
  // A build behind or ahead of the hub's is listed up top, like reachability.
  const buildRow = !node.build || node.build.level === "green" ? null : el("ul", {}, row(node.name, node.build, node.online));
  const body = stale && all.length
    ? el("div", { class: "stale" }, el("p", { class: "muted" }, `Last known levels, from ${ago(node.last_seen)}; not counted while the node is offline.`), LEVELS.map((level) => group(node.name, level, by(level), true)))
    : LEVELS.map((level) => group(node.name, level, by(level), false));
  const none = !all.length ? el("p", { class: "muted" }, node.online ? "This node manager serves no status yet: update it to a build with GET /v1/status." : "No status received from this node yet.") : null;
  return el(
    "section",
    { class: `node status-card ${stale ? "offline" : ""}`, "aria-label": `${node.name}: ${WORDS[node.worst]}` },
    el("header", {}, mark(node.worst), el("h2", {}, el("a", { href: `#/status?${new URLSearchParams({ node: node.name })}`, title: "Every indicator of this system" }, node.name)), el("span", { class: "level-word" }, WORDS[node.worst]), el("span", { class: "muted" }, node.online ? tally(node.status ?? {}) : node.reach.text)),
    reachRow,
    buildRow,
    none,
    body,
  );
}

/** Draw the Status view. The fleet's status is fetched on every
 *  draw: it is small, and the hub answers from its cache. */
export async function render(view) {
  const turn = ++drawn;
  if (!view.querySelector(".status-view")) view.replaceChildren(el("p", { class: "muted status-view" }, "Asking the hub for the fleet's status..."));
  let answer;
  try {
    answer = await api("/api/status");
  } catch (error) {
    answer = { ok: false, data: { error: error.message } };
  }
  // A newer draw, or another view, took over while waiting.
  if (turn !== drawn || !location.hash.startsWith("#/status")) return;
  if (!answer.ok) return view.replaceChildren(el("p", { class: "error status-view" }, answer.data?.error ?? `The hub answered HTTP ${answer.status}.`));
  const fleet = answer.data;
  const worst = LEVELS.find((level) => fleet[level] > 0 && level !== "gray") ?? "gray";
  const wanted = readState().get("node");
  const one = fleet.nodes.find((n) => n.name === wanted);
  const body = one
    ? systemTab(one)
    : [
        el("p", { class: "fleet-line" }, mark(worst), el("strong", {}, ` Fleet: ${tally(fleet)}`), el("span", { class: "muted" }, ` across ${fleet.nodes.length} ${fleet.nodes.length === 1 ? "node" : "nodes"}`)),
        wanted ? el("p", { class: "error" }, `This hub knows no node named ${wanted}.`) : null,
        el("div", { class: "status-cards" }, fleet.nodes.map(card)),
      ];
  view.replaceChildren(
    el(
      "div",
      { class: "status-view" },
      tabs(fleet.nodes, one?.name),
      body,
      el("p", { class: "muted legend" }, mark("red"), " action needed ", mark("yellow"), " attention ", mark("green"), " OK ", mark("gray"), " unknown: not measured, never counted as good. Limits are in each node's thresholds file (config/status.toml)."),
    ),
  );
}
