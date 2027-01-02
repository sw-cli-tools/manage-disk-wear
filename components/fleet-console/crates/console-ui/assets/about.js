// The About dialog: what this console is, the hub's build as
// build(<host> <commit> <time>), where the code is, copyright and
// license. The repository link comes from the hub (GET /api/about),
// so the page itself names no other host.

import { el, api } from "/assets/util.js";

const VIEWS = [
  ["Status", "what needs attention on each node, worst first, with what to do about each line."],
  ["Projects", "every checkout on every node: size, build output, git state, saga step, agent; open a terminal, launch an agent or clean build output."],
  ["Systems", "each node's hardware, swap, file systems and drive wear, the build it runs, and an Update button."],
  ["Models", "GPUs (busy, memory, processes), model servers, and the models downloaded on each node."],
  ["Terminal", "a tmux session on any node, chosen from a picker of recently used sessions."],
];

/** Open the About dialog. */
async function open() {
  const build = el("p", { class: "mono" }, "build(\u2026)");
  const repo = el("p", {}, "Source: asking the hub\u2026");
  const dialog = el(
    "dialog",
    { class: "about" },
    el(
      "form",
      { method: "dialog" },
      el("h2", {}, el("img", { class: "logo", src: "/assets/favicon.svg", alt: "", width: 28, height: 28 }), " Fleet console"),
      el("p", {}, "SSD wear and work placement across the fleet: see where write-heavy work runs, and move it off the machines whose SSDs cannot be replaced."),
      el("ul", {}, VIEWS.map(([name, what]) => el("li", {}, el("strong", {}, name), `: ${what}`))),
      el("p", { class: "muted" }, "Look up (in the header) shows one stat or check across every system: start typing, choose from the list."),
      build,
      repo,
      el("p", {}, "Copyright (c) 2026 Michael A Wright. License: MIT."),
      el("div", { class: "actions" }, el("button", { type: "submit" }, "Close")),
    ),
  );
  dialog.addEventListener("close", () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();
  const answer = await api("/api/about");
  const a = answer.ok ? answer.data : {};
  build.textContent = `build(${a.hub ?? "?"} ${a.commit ?? "unstaged"} ${a.built_at ?? "unknown time"})`;
  build.title = `fleetctl ${a.build ?? "not a staged build"}, compatibility ${a.compat ?? "?"}`;
  const link = (href, text) => el("a", { href, target: "_blank", rel: "noopener" }, text);
  const parts = a.repository ? [link(a.repository, a.repository), " (", link(`${a.repository}/blob/main/LICENSE`, "LICENSE"), ")"] : ["unknown"];
  repo.replaceChildren("Source: ", ...parts);
}

/** Wire the header's About button. */
export function about() {
  document.getElementById("about").addEventListener("click", open);
}
