// Launch an agent session in a checkout (PTY-5, CAT-6): choose
// one of the agent CLIs and model endpoints the node defines,
// see the command that will run, and start it in a new tmux
// session that carries its declaration. The node does all the
// checking and the work; this dialog only asks.

import { el, api } from "/assets/util.js";

/** The endpoints `agent` can use. */
export function endpointsFor(choices, agent) {
  return (choices.endpoints ?? []).filter((e) => !e.agents?.length || e.agents.includes(agent));
}

/** The command line a launch would run, placeholders filled in
 *  where an endpoint gives the value. */
export function preview(agent, endpoint) {
  const fill = (text) => text.replaceAll("{model}", endpoint?.model ?? "{model}").replaceAll("{url}", endpoint?.url ?? "{url}");
  return [agent.program, ...(agent.args ?? [])].map(fill).join(" ");
}

/** Open the launch dialog for the checkout at `path` on `node`. */
export async function openLaunch(node, path) {
  const body = el("div", { role: "status", "aria-live": "polite" }, el("p", { class: "muted" }, "Asking the node what it can launch..."));
  const start = el("button", { type: "button", disabled: true }, "Launch");
  const close = el("button", { type: "button" }, "Close");
  const dialog = el("dialog", { class: "clean launch", "aria-labelledby": "launch-title" }, el("h2", { id: "launch-title" }, "Launch an agent session"), el("p", { class: "path" }, `${node}: ${path}`), body, el("div", { class: "actions" }, close, " ", start));
  close.addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();

  let answer;
  try {
    answer = await api(`/api/agents/${encodeURIComponent(node)}`);
  } catch (error) {
    answer = { ok: false, data: { error: error.message } };
  }
  if (!answer.ok) return body.replaceChildren(el("p", { class: "error" }, answer.data?.error ?? `HTTP ${answer.status}`));
  const choices = answer.data;
  if (!choices.agents?.length) return body.replaceChildren(el("p", {}, `No agent CLIs are defined on ${node}. Add [[agents]] to its models configuration (see config/models.toml).`));

  const agents = el("select", { id: "launch-agent" }, choices.agents.map((a) => el("option", { value: a.name }, a.name)));
  const endpoints = el("select", { id: "launch-endpoint" });
  const command = el("code", { class: "launch-command" });
  const note = el("p", { class: "muted" });
  const problem = el("p", { class: "error" });
  const chosen = () => ({ agent: choices.agents.find((a) => a.name === agents.value), endpoint: endpointsFor(choices, agents.value).find((e) => e.name === endpoints.value) });

  const sync = () => {
    const { agent, endpoint } = chosen();
    command.textContent = preview(agent, endpoint);
    const missing = (agent.needs_model && !endpoint) || (agent.needs_url && !endpoint?.url);
    note.textContent = endpoint
      ? `Declared for the session: ${agent.name} / ${endpoint.model}${endpoint.provider ? `, ${endpoint.provider}` : ""}${endpoint.runs_on ? ` @ ${endpoint.runs_on}` : ""}.`
      : `Declared for the session: ${agent.name}; its model stays unknown unless it is detected or declared later.`;
    problem.textContent = !choices.enabled ? `Sessions cannot be started on ${node}: set [terminal] enabled = true in its node configuration.` : missing ? `${agent.name} needs ${agent.needs_model && !endpoint ? "a model" : "an endpoint with a URL"}: choose one.` : "";
    start.disabled = !choices.enabled || missing;
  };
  const fillEndpoints = () => {
    const agent = choices.agents.find((a) => a.name === agents.value);
    const usable = endpointsFor(choices, agent.name);
    const none = agent.needs_model ? [] : [el("option", { value: "" }, "no model chosen")];
    endpoints.replaceChildren(...none, ...usable.map((e) => el("option", { value: e.name }, `${e.name}${e.runs_on ? ` (${e.runs_on})` : ""}`)));
    sync();
  };
  agents.addEventListener("change", fillEndpoints);
  endpoints.addEventListener("change", sync);

  start.addEventListener("click", async () => {
    const { agent, endpoint } = chosen();
    start.disabled = true;
    problem.textContent = "";
    note.textContent = "Starting...";
    const sent = { path, agent: agent.name, ...(endpoint ? { endpoint: endpoint.name } : {}) };
    const made = await api(`/api/launch/${encodeURIComponent(node)}`, sent);
    if (!made.ok) {
      sync();
      problem.textContent = made.data?.error ?? `HTTP ${made.status}`;
      return;
    }
    dialog.close();
    location.hash = `#/terminal?${new URLSearchParams({ node, session: made.data.session })}`;
  });

  body.replaceChildren(
    el("div", { class: "launch-row" }, el("label", { for: "launch-agent" }, "Agent"), agents),
    el("div", { class: "launch-row" }, el("label", { for: "launch-endpoint" }, "Model"), endpoints),
    el("p", {}, "Runs in the checkout, in a new tmux session: ", command),
    note,
    problem,
  );
  fillEndpoints();
}
