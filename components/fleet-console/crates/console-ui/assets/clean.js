// Build cleanup of one checkout (CLN-2..4): choose a level, see
// the dry run, then delete only after typing the checkout's
// directory name. The node that owns the checkout does all the
// checking and the work; this dialog only asks.

import { el, api, bytes } from "/assets/util.js";

const LEVELS = [
  ["incremental", "Incremental only", "Removes incremental/ in each profile. The next build is a little slower."],
  ["keep-binaries", "Keep binaries", "Removes everything in each profile except the executables and libraries at its top. They keep working; the next build starts from zero."],
  ["profile", "Whole profiles", "Removes target/debug, target/release and the like, binaries included."],
  ["target", "Whole target directory", "Removes every Cargo target directory of the checkout."],
];

/** Open the cleanup dialog for the checkout at `path` on `node`.
 *  `done` is called after a deletion, so the page can refresh. */
export function openClean(node, path, done) {
  const state = { level: "keep-binaries", answer: null, asks: 0, deleted: false };
  const listing = el("div", { class: "clean-plan", role: "status", "aria-live": "polite" });
  const confirm = el("input", { id: "clean-confirm", autocomplete: "off", spellcheck: "false" });
  const confirmLabel = el("label", { for: "clean-confirm" });
  const remove = el("button", { type: "button", class: "danger", disabled: true }, "Delete");
  const close = el("button", { type: "button" }, "Close");
  const confirmBox = el("div", { class: "clean-confirm", hidden: true }, confirmLabel, confirm);

  const ready = () => {
    const a = state.answer;
    return Boolean(a?.ok && a.data.remote && a.data.plan.items.length && !(a.data.plan.blocked ?? []).length && confirm.value === a.data.confirm);
  };
  const sync = () => {
    remove.disabled = !ready();
  };

  const table = (items, total, verb) =>
    el(
      "table",
      {},
      el("tbody", {}, items.map((item) => el("tr", {}, el("td", { class: "num" }, bytes(item.bytes)), el("td", { class: "path", title: item.path }, item.path.startsWith(`${path}/`) ? item.path.slice(path.length + 1) : item.path)))),
      el("tfoot", {}, el("tr", {}, el("td", { class: "num" }, bytes(total)), el("td", {}, `total ${verb}`))),
    );

  const drawPlan = () => {
    const a = state.answer;
    confirmBox.hidden = true;
    if (!a) return listing.replaceChildren(el("p", { class: "muted" }, "Working out what this level would remove..."));
    if (!a.ok) return listing.replaceChildren(el("p", { class: "error" }, a.data?.error ?? `HTTP ${a.status}`));
    const { plan, remote } = a.data;
    const parts = [el("p", {}, el("strong", {}, "Dry run: nothing has been deleted."))];
    if (!plan.items.length) parts.push(el("p", {}, "Nothing to remove at this level."));
    else parts.push(el("div", { class: "table-wrap" }, table(plan.items, plan.total_bytes, "would be freed")));
    for (const why of plan.blocked ?? []) parts.push(el("p", { class: "error" }, `Blocked: ${why}`));
    if (plan.items.length && state.level !== "incremental") parts.push(el("p", { class: "muted" }, "The next build here writes about this much back to the same drive."));
    if (!remote) parts.push(el("p", { class: "warn" }, `Deleting from the console is off on ${node}. Set [clean] remote = true in its config/node.toml, or run fleetctl clean there.`));
    listing.replaceChildren(...parts);
    if (remote && plan.items.length && !(plan.blocked ?? []).length) {
      confirmLabel.replaceChildren("To delete, type the checkout's directory name: ", el("code", {}, a.data.confirm));
      confirmBox.hidden = false;
    }
  };

  const ask = async () => {
    const mine = ++state.asks;
    state.answer = null;
    confirm.value = "";
    drawPlan();
    sync();
    const answer = await api(`/api/clean/${encodeURIComponent(node)}/plan`, { path, level: state.level });
    if (mine !== state.asks) return;
    state.answer = answer;
    drawPlan();
    sync();
  };

  const levels = LEVELS.map(([value, label, what]) => {
    const radio = el("input", { type: "radio", name: "clean-level", value, checked: value === state.level });
    radio.addEventListener("change", () => {
      state.level = value;
      ask();
    });
    return el("label", { class: "clean-level" }, radio, el("span", {}, el("strong", {}, label), el("br"), el("span", { class: "muted" }, what)));
  });
  const fieldset = el("fieldset", {}, el("legend", {}, "How much to remove"), levels);

  const dialog = el(
    "dialog",
    { class: "clean" },
    el("h2", {}, "Clean build output"),
    el("p", { class: "path" }, `${node}: ${path}`),
    fieldset,
    listing,
    confirmBox,
    el("div", { class: "actions" }, close, " ", remove),
  );
  const shut = () => {
    dialog.close();
    dialog.remove();
    if (state.deleted) done();
  };
  close.addEventListener("click", shut);
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    shut();
  });
  confirm.addEventListener("input", sync);
  remove.addEventListener("click", async () => {
    if (!ready()) return;
    const body = { path, level: state.level, confirm: confirm.value };
    remove.disabled = true;
    fieldset.disabled = true;
    confirmBox.hidden = true;
    listing.replaceChildren(el("p", {}, "Deleting..."));
    const answer = await api(`/api/clean/${encodeURIComponent(node)}`, body);
    state.answer = null;
    if (!answer.ok) {
      fieldset.disabled = false;
      listing.replaceChildren(el("p", { class: "error" }, answer.data?.error ?? `HTTP ${answer.status}`), el("p", {}, "Choose a level to see the dry run again."));
      return;
    }
    state.deleted = true;
    const outcome = answer.data;
    listing.replaceChildren(
      el("p", {}, el("strong", {}, `Deleted: ${bytes(outcome.freed_bytes)} freed.`), " Every removed path is in the node's deletion log."),
      el("div", { class: "table-wrap" }, table(outcome.removed ?? [], outcome.freed_bytes, "freed")),
      (outcome.problems ?? []).map((why) => el("p", { class: "error" }, `Problem: ${why}`)),
      el("p", { class: "muted" }, "The sizes in the Projects view update after the node's next scan."),
    );
  });

  document.body.append(dialog);
  dialog.showModal();
  ask();
}
