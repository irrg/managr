// Pure logic for what the spaces mod shares, testable in Node.

// The key the rail's "here" reads (mods/apps/apps.js has the same; mods
// can't import each other). See mods/README.md, "Spaces providers".
export const SPACE_KEY = "spaces.current";

// How often it's shared again, unchanged, so readers can tell it's live.
export const REFRESH_MS = 1000;

// The space shown, from the window engine's spaces(): { index, name, apps
// (bundle ids with windows there, in window order), windows (their window
// server ids), elsewhere (bundle ids with windows only on other spaces),
// spaces (every space: { index, name, active, windows }, each window as
// windows() has them: { id, pid, bundle, app, title, focused, frame }),
// at }; null when none is shown (the engine isn't answering).
export function current(spaces = [], now = Date.now()) {
  const active = spaces.find((s) => s.is_active);
  if (!active) return null;
  const apps = [];
  const windows = [];
  for (const w of active.windows ?? []) {
    if (w.bundle_id && !apps.includes(w.bundle_id)) apps.push(w.bundle_id);
    if (w.window_server_id != null) windows.push(w.window_server_id);
  }
  const elsewhere = [];
  for (const s of spaces) {
    if (s === active) continue;
    for (const w of s.windows ?? []) if (w.bundle_id && !apps.includes(w.bundle_id) && !elsewhere.includes(w.bundle_id)) elsewhere.push(w.bundle_id);
  }
  const list = spaces.map((s) => ({ index: s.index, name: s.name ?? "", active: Boolean(s.is_active), windows: (s.windows ?? []).filter((w) => w.window_server_id != null).map(window) }));
  return { index: active.index, name: active.name ?? "", apps, windows, elsewhere, spaces: list, at: now };
}

// One of the engine's windows as windows() has them (its id the window
// server id), so readers treat both alike.
function window(w) {
  const f = w.frame;
  return {
    id: w.window_server_id,
    pid: w.id?.pid ?? null,
    bundle: w.bundle_id ?? "",
    app: w.app_name ?? "",
    title: w.title ?? "",
    focused: Boolean(w.is_focused),
    frame: f ? { x: f.origin?.x ?? 0, y: f.origin?.y ?? 0, width: f.size?.width ?? 0, height: f.size?.height ?? 0 } : null,
  };
}

// What a request (request("spaces", verb, args), taken from nextRequest())
// asks of the engine, as steps: { switch: index } | { move: window server
// id, to: index } | { focus: engine window }. Verbs: switch {index},
// moveWindow {window, index}, bring {window, index} (moved there and
// focused, no switch), focus {window} (a window on another space is shown
// there first). Nothing for a verb or window it doesn't know.
export function steps(verb, args = {}, spaces = []) {
  const find = (id) => {
    for (const s of spaces) for (const w of s.windows ?? []) if (w.window_server_id === id) return { s, w };
    return null;
  };
  if (verb === "switch" && Number.isInteger(args?.index)) return [{ switch: args.index }];
  if (verb === "moveWindow" && typeof args?.window === "number" && Number.isInteger(args?.index)) return [{ move: args.window, to: args.index }];
  // Moved here and brought forward, staying here: the engine's list still
  // has it where it was, so no switch.
  if (verb === "bring" && typeof args?.window === "number" && Number.isInteger(args?.index)) {
    const at = find(args.window);
    return at ? [{ move: args.window, to: args.index }, { focus: at.w }] : [{ move: args.window, to: args.index }];
  }
  if (verb === "focus" && typeof args?.window === "number") {
    const at = find(args.window);
    if (!at) return [];
    return at.s.is_active ? [{ focus: at.w }] : [{ switch: at.s.index }, { focus: at.w }];
  }
  return [];
}

// Whether to share `next` now: it changed (`at` aside), or the last one
// shared (`last`) is REFRESH_MS old.
export function shouldShare(last, next, now = Date.now()) {
  if (!last || !next) return last !== next;
  const same = JSON.stringify({ ...last, at: 0 }) === JSON.stringify({ ...next, at: 0 });
  return !same || now - last.at >= REFRESH_MS;
}
