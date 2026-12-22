// Pure logic for the popover, testable in Node.

// An app's windows on every space, from spaces(); without the window
// engine's spaces, from Managr's own reader (`windows`, windows()), in the
// same shape (no `id` or `space`; `pid` instead).
export function appWindows(bundle, spaces = [], windows = []) {
  if (!spaces.length) return windows.filter((w) => w.bundle === bundle).map(fromReader);
  return spaces.flatMap((s) => s.windows.map((w) => ({ ...w, space: s.index }))).filter((w) => w.bundle_id === bundle);
}

// A window from windows() as spaces() has them.
export function fromReader(w) {
  return {
    window_server_id: w.id,
    pid: w.pid,
    title: w.title,
    bundle_id: w.bundle,
    app_name: w.app,
    is_focused: Boolean(w.focused),
    minimized: Boolean(w.minimized),
    frame: { origin: { x: w.frame?.x ?? 0, y: w.frame?.y ?? 0 }, size: { width: w.frame?.width ?? 0, height: w.frame?.height ?? 0 } },
    space: null,
  };
}

// How to bring a window forward: through the window engine for one of its
// windows (it has an `id`), else Managr's reader by its window server id.
// { engine: window } | { raise: id } | null.
export function focusPlan(w) {
  if (w?.id?.pid != null) return { engine: w };
  const id = w?.window_server_id ?? (typeof w?.id === "number" ? w.id : null);
  return id == null ? null : { raise: id };
}

// Whether `w` is its app's front window: by the window server's front
// window (`front`, its id) when known, else the window engine's focus.
export function isCurrent(w, front) {
  if (front != null && w.window_server_id != null) return w.window_server_id === front;
  return Boolean(w.is_focused);
}

// What the popover shows for an app: the mod
// its route gives, except the window preview, which needs a window (the
// biggest) and the preview setting on; otherwise its windows as a list.
export function contentFor(route, windows, previewOn, now) {
  const listed = { list: windows };
  if (!route) return listed;
  if (route !== "window") return { mod: route };
  const big = windows
    .filter((w) => w.window_server_id != null)
    .reduce((a, w) => (!a || area(w) > area(a) ? w : a), null);
  if (!big || previewOn === false) return listed;
  return { mod: route, window: { id: big.window_server_id, title: big.title, app: big.app_name ?? "", opened: now } };
}

function area(w) {
  return (w.frame?.size?.width ?? 0) * (w.frame?.size?.height ?? 0);
}

// Where the popover is now: opened at `at`, then fitted to `size` with
// its top kept ("start"), its bottom ("end") or its middle ("center").
export function popRect(at, size, fit, visible = null) {
  let y = fit === "end" ? at.y + at.height - size.height : fit === "center" ? at.y + at.height / 2 - size.height / 2 : at.y;
  // Then inside the screen's usable area (`visible`), as Managr moves the
  // window: one near an edge slides back on.
  if (visible) y = Math.min(Math.max(y, visible.y), visible.y + visible.height - size.height);
  return { x: at.x, y, width: size.width, height: size.height };
}

// Whether the pointer keeps the popover open: over the icon, over the
// popover, or crossing the gap between them (whichever side it's on).
export function keepsOpen(p, anchor, pop) {
  const inside = (r) => p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height;
  let bridge = null;
  if (pop.x >= anchor.x + anchor.width) bridge = { x: anchor.x + anchor.width, y: anchor.y, width: pop.x - anchor.x - anchor.width, height: anchor.height };
  else if (pop.x + pop.width <= anchor.x) bridge = { x: pop.x + pop.width, y: anchor.y, width: anchor.x - pop.x - pop.width, height: anchor.height };
  else if (pop.y + pop.height <= anchor.y) bridge = { x: anchor.x, y: pop.y + pop.height, width: anchor.width, height: anchor.y - pop.y - pop.height };
  return inside(anchor) || inside(pop) || (bridge !== null && inside(bridge));
}

// The most rows a list shows; the rest are counted.
export const MAX_ROWS = 14;

// The rows to show from a longer list, and how many are left out.
export function capped(list, max = MAX_ROWS) {
  return { shown: list.slice(0, max), more: Math.max(0, list.length - max) };
}

// The popover's hint: a browser's tab count once read,
// else how many windows.
export function hintFor(tabs, windows) {
  if (Array.isArray(tabs)) return `${tabs.length} ${tabs.length === 1 ? "tab" : "tabs"}`;
  return `${windows} ${windows === 1 ? "window" : "windows"}`;
}

// Herdr's hint: how many agents, else how many terminals.
export function agentHint(list = []) {
  const n = list.filter((a) => a.is_agent).length;
  if (n === 0) return `${list.length} ${list.length === 1 ? "terminal" : "terminals"}`;
  return `${n} ${n === 1 ? "agent" : "agents"}`;
}

// How an agent's state looks: its icon and tone.
export function agentLook(a) {
  if (!a.is_agent) return { icon: "terminal", tone: "plain" };
  return (
    {
      blocked: { icon: "circle-alert", tone: "high" },
      error: { icon: "circle-x", tone: "high" },
      working: { icon: "loader", tone: "normal" },
      done: { icon: "circle-check", tone: "plain" },
      idle: { icon: "circle-pause", tone: "dim" },
    }[a.activity] ?? { icon: "circle", tone: "plain" }
  );
}
