// Fleet console entry point: fetch /api/fleet from this hub, pick
// the view from the URL hash, and redraw on refresh.

import { render as renderProjects } from "/assets/projects.js";
import { render as renderSystems } from "/assets/systems.js";
import { render as renderStatus } from "/assets/status.js";
import { render as renderModels, leave as leaveModels } from "/assets/models.js";
import { render as renderTerminal, leave as leaveTerminal } from "/assets/terminal.js";
import { ago } from "/assets/util.js";
import { lookup } from "/assets/lookup.js";
import { about } from "/assets/about.js";

const VIEWS = { status: renderStatus, projects: renderProjects, systems: renderSystems, models: renderModels, terminal: renderTerminal };
const REFRESH_MS = 30_000;
const TOKEN_KEY = "fleet-console-token";

const view = document.getElementById("view");
const status = document.getElementById("status");
const dialog = document.getElementById("token-dialog");
const tokenInput = document.getElementById("token-input");
const tokenError = document.getElementById("token-error");
let fleet = null;

function currentView() {
  const name = location.hash.slice(2).split("?")[0];
  return name in VIEWS ? name : "projects";
}

function draw() {
  const name = currentView();
  for (const link of document.querySelectorAll("nav a")) {
    link.dataset.view === name ? link.setAttribute("aria-current", "page") : link.removeAttribute("aria-current");
  }
  // The terminal keeps its connection across refreshes; leaving
  // the view closes it (the tmux session keeps running).
  if (name !== "terminal") leaveTerminal();
  // The Models view polls GPUs only while it is shown.
  if (name !== "models") leaveModels();
  document.body.classList.toggle("fills", name === "terminal");
  if (fleet) VIEWS[name](view, fleet, load);
}

async function load() {
  const token = sessionStorage.getItem(TOKEN_KEY);
  let response;
  try {
    response = await fetch("/api/fleet", { headers: token ? { Authorization: `Bearer ${token}` } : {} });
  } catch (error) {
    status.textContent = `Hub not reachable: ${error.message}`;
    status.classList.add("error");
    return;
  }
  if (response.status === 401) {
    tokenError.hidden = !token;
    sessionStorage.removeItem(TOKEN_KEY);
    if (!dialog.open) dialog.showModal();
    return;
  }
  if (!response.ok) {
    status.textContent = `Hub answered HTTP ${response.status}`;
    status.classList.add("error");
    return;
  }
  const typing = document.activeElement?.matches?.("input[type=search]");
  fleet = await response.json();
  status.classList.remove("error");
  status.textContent = `${fleet.hub}, updated ${ago(fleet.generated_at)}`;
  lookup(fleet);
  // Do not rebuild the page under someone typing in the search box.
  if (!typing || !view.hasChildNodes()) draw();
}

dialog.addEventListener("close", () => {
  if (tokenInput.value) sessionStorage.setItem(TOKEN_KEY, tokenInput.value.trim());
  tokenInput.value = "";
  load();
});
document.getElementById("refresh").addEventListener("click", load);
about();
window.addEventListener("hashchange", draw);
setInterval(load, REFRESH_MS);
draw();
load();
