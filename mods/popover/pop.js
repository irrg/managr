// Pure logic for the popover, testable in Node.

// The spaces provider's spaces, from what it shares under "spaces.current"
// (`current`): each { index, name, active, windows }, its windows as
// windows() has them. Empty without a provider (or a value gone stale, 3 s
// old: mods/apps/apps.js has the same rule): then there are no spaces.
export const SPACE_KEY = "spaces.current";
export function spacesFrom(current, now = Date.now()) {
  if (current == null || typeof current.index !== "number") return [];
  if (typeof current.at === "number" && now - current.at > 3000) return [];
  return Array.isArray(current.spaces) ? current.spaces : [];
}

// An app's windows: on every space, from the spaces provider's `spaces`
// (spacesFrom()), each with its `space`; without one, from Managr's own
// reader (`windows`, windows()), `space` null.
export function appWindows(bundle, spaces = [], windows = []) {
  if (!spaces.length) return windows.filter((w) => w.bundle === bundle).map((w) => fromReader(w));
  return spaces.flatMap((s) => s.windows.filter((w) => w.bundle === bundle).map((w) => fromReader(w, s.index)));
}

// A window as the popover draws it, from windows() (or a provider's,
// shaped alike), on `space` (null: no spaces).
export function fromReader(w, space = null) {
  return {
    window_server_id: w.id,
    pid: w.pid,
    title: w.title,
    bundle_id: w.bundle,
    app_name: w.app,
    is_focused: Boolean(w.focused),
    minimized: Boolean(w.minimized),
    frame: { origin: { x: w.frame?.x ?? 0, y: w.frame?.y ?? 0 }, size: { width: w.frame?.width ?? 0, height: w.frame?.height ?? 0 } },
    space,
  };
}

// How to bring a window forward: through the spaces provider for one on a
// space (it shows that space first), else Managr's reader, by its window
// server id. { spaces: id } | { raise: id } | null.
export function focusPlan(w) {
  const id = w?.window_server_id ?? (typeof w?.id === "number" ? w.id : null);
  if (id == null) return null;
  return w.space != null ? { spaces: id } : { raise: id };
}

// Each window's note in the list: the name of the space it's on when
// that's another (yours from `names`, else the provider's), else null.
// Without spaces, always null.
export function elsewhereOf(w, spaces = [], names = []) {
  if (w.space == null || !spaces.length) return null;
  const here = spaces.find((s) => s.active)?.index;
  if (w.space === here) return null;
  return names[w.space]?.name ?? (spaces.find((s) => s.index === w.space)?.name || `Space ${w.space + 1}`);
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
