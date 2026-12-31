// Colors for the Terminal view: each host gets its own color, shown
// in italic, and each project its own color, shown in bold. Hosts
// are few, so each takes a plainly different named color.
// Projects are many: a name similar to another (by shared letter
// pairs) is pushed far from it in hue, while unrelated names may
// land on similar shades. Colors depend only on the set of names,
// so they stay the same from one refresh to the next until a host
// or project comes or goes.

import { el } from "/assets/util.js";

/** Candidate hues for projects, in degrees. */
const HUES = 36;
/** Every pair is pushed apart a little, so unrelated names still
 *  spread over the wheel; similar names are pushed much harder. */
const SPREAD = 0.04;

/** A light color, readable on the dark background. */
const shade = (hue, lightness = 70) => `hsl(${Math.round(hue) % 360} 70% ${lightness}%)`;

/** Letter pairs of a name, with their counts. */
function pairs(name) {
  const text = name.toLowerCase().replace(/[^a-z0-9]+/g, " ");
  const out = new Map();
  for (let at = 0; at + 1 < text.length; at += 1) {
    const pair = text.slice(at, at + 2);
    if (!pair.includes(" ")) out.set(pair, (out.get(pair) ?? 0) + 1);
  }
  return out;
}

/** How alike two names are, 0 (nothing shared) to 1 (the same
 *  letter pairs): the Dice coefficient over letter pairs. */
export function similarity(a, b) {
  const one = pairs(a);
  const two = pairs(b);
  let total = 0;
  let shared = 0;
  for (const count of one.values()) total += count;
  for (const [pair, count] of two) {
    total += count;
    shared += Math.min(count, one.get(pair) ?? 0);
  }
  return total ? (2 * shared) / total : a === b ? 1 : 0;
}

/** Colors for hosts: plainly different named colors, each light
 *  enough to read on the dark background. */
const HOST_COLORS = [
  ["red", "#ff6b6b"],
  ["green", "#5fd068"],
  ["blue", "#5c9dff"],
  ["yellow", "#ffd84d"],
  ["violet", "#c58cff"],
  ["orange", "#ff9f43"],
  ["brown", "#c8956a"],
  ["white", "#f2f2f2"],
];

/** Host name to color: hosts in name order take the named colors in
 *  turn (beast48 red, large12 green, max blue, super yellow); a ninth
 *  host starts the list again. */
export function hostColors(hosts) {
  const list = [...new Set(hosts)].filter(Boolean).sort();
  return new Map(list.map((host, at) => [host, HOST_COLORS[at % HOST_COLORS.length][1]]));
}

/** Project name to color. Names in order, each takes the hue that
 *  is farthest from the names most like it. */
export function projectColors(names) {
  const list = [...new Set(names)].filter(Boolean).sort();
  const hues = new Map();
  for (const name of list) {
    let best = 0;
    let lowest = Infinity;
    for (let step = 0; step < HUES; step += 1) {
      const hue = (step * 360) / HUES;
      let cost = 0;
      for (const [other, taken] of hues) {
        const gap = Math.min(Math.abs(hue - taken), 360 - Math.abs(hue - taken)) / 180;
        const near = (1 - gap) ** 2;
        cost += (similarity(name, other) + SPREAD) * near;
      }
      if (cost < lowest - 1e-9) {
        lowest = cost;
        best = hue;
      }
    }
    hues.set(name, best);
  }
  return new Map([...hues].map(([name, hue]) => [name, shade(hue)]));
}

/** A host name, italic in its color. */
export function hostSpan(host, colors) {
  return el("span", { class: "host-name", style: { color: colors.get(host) ?? "inherit" } }, host);
}

/** A project name, bold in its color. */
export function projectSpan(project, colors) {
  return el("span", { class: "project-name", style: { color: colors.get(project) ?? "inherit" } }, project);
}

/** How many of `shown` each host has, most first: each host in its
 *  color (taken over `all`, so a filter does not change it), its
 *  count, and what `extra` says of its rows. */
export function perHost(shown, all, extra = () => "") {
  const colors = hostColors(all.map((r) => r.node));
  const groups = new Map();
  for (const r of shown) groups.set(r.node, [...(groups.get(r.node) ?? []), r]);
  const order = [...groups].sort((a, b) => b[1].length - a[1].length || a[0].localeCompare(b[0]));
  const parts = order.map(([host, list], at) => [at ? ", " : "", hostSpan(host, colors), ` ${list.length}`, extra(list)]);
  return el("p", { class: "summary per-host" }, order.length ? ["Per host: ", ...parts.flat()] : "");
}
