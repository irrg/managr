// Pure logic for popover-next, testable in Node.

// An app's windows on every space, from spaces().
export function appWindows(bundle, spaces = []) {
  return spaces.flatMap((s) => s.windows.map((w) => ({ ...w, space: s.index }))).filter((w) => w.bundle_id === bundle);
}

// What the popover shows for an app, as the Rust rail decides it: the mod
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

// Whether the pointer keeps the popover open: over the icon, over the
// popover, or crossing the gap between them.
export function keepsOpen(p, anchor, pop) {
  const inside = (r) => p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height;
  const bridge = { x: anchor.x, y: Math.min(anchor.y, pop.y), width: pop.x - anchor.x, height: Math.max(anchor.height, 40) };
  return inside(anchor) || inside(pop) || inside(bridge);
}

// The most rows a list shows; the rest are counted.
export const MAX_ROWS = 14;

// The rows to show from a longer list, and how many are left out.
export function capped(list, max = MAX_ROWS) {
  return { shown: list.slice(0, max), more: Math.max(0, list.length - max) };
}
