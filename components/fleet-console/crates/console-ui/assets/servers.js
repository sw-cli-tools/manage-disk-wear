// Model servers (LLM-4, LLM-5): every node's configured servers
// in one table, with their state, what they hold, who uses them,
// a link to each server's console, and Start / Stop on nodes
// that allow it.

import { el, bytes, api, agentText } from "/assets/util.js";

/** Node name -> { list } or { error }. */
const servers = new Map();
const STATE_CLASS = { healthy: "ok", running: "ok", starting: "warn", failing: "bad", stopped: "" };

/** Ask every online node for its servers. */
export async function pollServers(nodes) {
  await Promise.all(
    nodes.filter((n) => n.online).map(async (node) => {
      try {
        const answer = await api(`/api/servers/${encodeURIComponent(node.name)}`);
        servers.set(node.name, answer.ok ? { list: answer.data } : { error: answer.data?.error ?? `HTTP ${answer.status}` });
      } catch (error) {
        servers.set(node.name, { error: error.message });
      }
    }),
  );
}

/** "3 h 05 min" for seconds of uptime. */
export function uptime(seconds) {
  if (seconds === null || seconds === undefined) return "";
  if (seconds < 60) return `${seconds} s`;
  const minutes = Math.floor(seconds / 60);
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, "0")} min`;
}

/** The catalog sessions, on any node, whose declared or detected
 *  model is this server's name and that do not name another node
 *  as where the model runs. */
export function users(fleet, node, name) {
  const out = [];
  for (const other of fleet.nodes) {
    for (const session of other.sessions?.sessions ?? []) {
      const agent = session.agent;
      if (!agent || agent.model !== name) continue;
      if (agent.runs_on && agent.runs_on !== node) continue;
      out.push({ node: other.name, session: session.name, text: agentText(agent), terminals: other.online && other.sessions?.terminals !== false });
    }
  }
  return out;
}

function row(fleet, node, list, server, redraw, say) {
  const live = server.state !== "stopped";
  const console_ = new URLSearchParams({ node: node.name, session: server.session });
  const act = async (action) => {
    say(`${action === "start" ? "Starting" : "Stopping"} ${server.name} on ${node.name}...`);
    const answer = await api(`/api/servers/${encodeURIComponent(node.name)}/${encodeURIComponent(server.name)}/${action}`, {});
    if (answer.ok) {
      servers.set(node.name, { list: answer.data });
      say("");
    } else {
      say(`${server.name} on ${node.name}: ${answer.data?.error ?? `HTTP ${answer.status}`}`, true);
    }
    redraw();
  };
  const button = (action, label) => {
    const b = el("button", { type: "button", "aria-label": `${label} ${server.name} on ${node.name}` }, label);
    b.addEventListener("click", () => act(action));
    return b;
  };
  const running = server.state !== "stopped" && server.state !== "failing";
  const actions = list.remote ? [running ? button("stop", "Stop") : button("start", server.state === "failing" ? "Restart" : "Start"), server.state === "failing" ? button("stop", "Clear") : null] : [el("span", { class: "muted", title: "Set [control] remote = true in this node's models configuration, or run fleetctl server there" }, "on the node only")];
  const held = server.memory_bytes === undefined ? (live && server.pid ? "n/a" : "") : bytes(server.memory_bytes);
  const expected = server.expected_memory_bytes === undefined ? "" : ` (expected ${bytes(server.expected_memory_bytes)})`;
  const used = users(fleet, node.name, server.name);
  return el(
    "tr",
    {},
    el("td", {}, server.name),
    el("td", {}, node.name),
    el("td", { class: "wrap" }, el("span", { class: `tag ${STATE_CLASS[server.state] ?? ""}` }, server.state), server.detail ? el("div", { class: "muted" }, server.detail) : null),
    el("td", { class: "num" }, server.port ?? ""),
    el("td", { class: "num" }, server.pid ?? ""),
    el("td", { class: "num" }, uptime(server.uptime_seconds)),
    el("td", { class: "num" }, held, held || expected ? el("span", { class: "muted" }, expected) : null),
    el("td", { class: "num" }, server.gpu_memory_bytes === undefined ? (server.pid ? "n/a" : "") : bytes(server.gpu_memory_bytes)),
    el("td", {}, used.length ? used.map((u) => el("div", {}, u.terminals ? el("a", { href: `#/terminal?${new URLSearchParams({ node: u.node, session: u.session })}` }, `${u.node}: ${u.session}`) : `${u.node}: ${u.session}`)) : el("span", { class: "muted" }, "none")),
    el("td", {}, live ? el("a", { href: `#/terminal?${console_}` }, "Console") : null, " ", actions),
    el("td", { class: "path" }, server.model ?? ""),
  );
}

/** Draw the servers table into `box`. */
export function drawServers(box, fleet) {
  const message = box.querySelector("p.server-message") ?? el("p", { class: "server-message", role: "status" });
  const say = (text, bad = false) => {
    message.textContent = text;
    message.classList.toggle("error", bad);
  };
  const redraw = () => drawServers(box, fleet);
  const rows = [];
  const notes = [];
  for (const node of fleet.nodes) {
    const entry = servers.get(node.name);
    if (!node.online || !entry) continue;
    if (entry.error) notes.push(`${node.name}: ${entry.error}`);
    for (const problem of entry.list?.problems ?? []) notes.push(`${node.name}: ${problem}`);
    for (const server of entry.list?.servers ?? []) rows.push(row(fleet, node, entry.list, server, redraw, say));
  }
  const headings = ["Server", "Node", "State", "Port", "PID", "Up", "Memory", "GPU memory", "Used by", "", "Model"];
  const numeric = [3, 4, 5, 6, 7];
  box.replaceChildren(
    message,
    notes.length ? el("ul", { class: "notes" }, notes.map((n) => el("li", {}, n))) : null,
    rows.length
      ? el("div", { class: "table-wrap" }, el("table", {}, el("thead", {}, el("tr", {}, headings.map((h, i) => el("th", { scope: "col", class: numeric.includes(i) ? "num" : null }, h)))), el("tbody", {}, rows)))
      : el("p", { class: "muted" }, "No model servers are defined. Add [[servers]] to a node's models configuration (see config/models.toml)."),
  );
}
