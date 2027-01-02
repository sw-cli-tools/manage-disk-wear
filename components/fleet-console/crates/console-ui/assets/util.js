// Shared helpers. Everything that reaches the page goes through
// el(), which sets text with textContent: data from nodes is never
// interpreted as HTML.

/** Create an element. `props` sets attributes (class, href, ...);
 *  children are nodes or strings. */
export function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === false || value === null || value === undefined) continue;
    if (key === "class") node.className = value;
    // Styles go through the style object: the page's content
    // security policy refuses style attributes.
    else if (key === "style") Object.assign(node.style, value);
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value === true ? "" : String(value));
  }
  for (const child of children.flat()) {
    if (child === null || child === undefined || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

/** Bytes in binary units, one decimal: 1.5 GiB. */
export function bytes(n) {
  if (n === null || n === undefined) return "unknown";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = n;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return unit === 0 ? `${n} B` : `${value.toFixed(1)} ${units[unit]}`;
}

/** "3 h ago", "2 d ago" for an RFC 3339 time; "never" for none. */
export function ago(stamp, now = Date.now()) {
  if (!stamp) return "never";
  const seconds = Math.max(0, Math.round((now - Date.parse(stamp)) / 1000));
  if (Number.isNaN(seconds)) return "unknown";
  if (seconds < 90) return `${seconds} s ago`;
  if (seconds < 90 * 60) return `${Math.round(seconds / 60)} min ago`;
  if (seconds < 36 * 3600) return `${Math.round(seconds / 3600)} h ago`;
  return `${Math.round(seconds / 86400)} d ago`;
}

/** The date part of an RFC 3339 time, or "unknown". */
export function day(stamp) {
  return stamp ? stamp.slice(0, 10) : "unknown";
}

/** Read the view state kept after "?" in the location hash. */
export function readState() {
  const [, query = ""] = location.hash.split("?");
  return new URLSearchParams(query);
}

/** Replace the view state in the hash without adding history. */
export function writeState(view, params) {
  const query = params.toString();
  history.replaceState(null, "", `#/${view}${query ? `?${query}` : ""}`);
}

const TOKEN_KEY = "fleet-console-token";

/** The hub token typed in this tab, or "" when none is needed. */
export function token() {
  return sessionStorage.getItem(TOKEN_KEY) ?? "";
}

/** GET a hub API path as JSON, or POST `body` to it as JSON.
 *  Resolves to { ok, status, data }. */
export async function api(path, body) {
  const held = token();
  const headers = held ? { Authorization: `Bearer ${held}` } : {};
  const options = body === undefined ? { headers } : { method: "POST", headers: { ...headers, "Content-Type": "application/json" }, body: JSON.stringify(body) };
  const response = await fetch(path, options);
  let data = null;
  try {
    data = await response.json();
  } catch {
    data = null;
  }
  return { ok: response.ok, status: response.status, data };
}

/** "claude / fable-5" for a session's agent; what is not known
 *  is shown as "unknown", and no agent at all as "". */
export function agentText(agent) {
  if (!agent) return "";
  const text = `${agent.cli ?? "unknown agent"} / ${agent.model ?? "unknown model"}`;
  return agent.runs_on ? `${text} @ ${agent.runs_on}` : text;
}
