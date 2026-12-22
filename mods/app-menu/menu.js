// Pure logic for the app menu, testable in Node.

// What the menu offers for an app: its windows (click to bring one
// forward), Open when it isn't running, Pin or Unpin, Show as Tile (when it
// has a mod of its own), Show in Finder, then Hide and Quit while it runs.
// With a spaces provider (a mod you add; none ships with 0.1), its windows
// come from the provider and those on other spaces say which. `state` is
// { spaces (the provider's, each { index, name, active, windows }; empty
// without one), pinned, tile (its own mod, or null), windows (Managr's own
// reader's, used without spaces) }.
export function menuItems(app, state) {
  // A tile (Managr's own window): only Close.
  if (app.tile) return [{ id: "close-tile", title: "Close" }];
  const { spaces = [], pinned = [], tile = null, windows = [] } = state;
  const { bundle, name, running } = app;
  const nameOf = (i) => spaces.find((s) => s.index === i)?.name || `Space ${i + 1}`;
  const items = [];
  for (const s of spaces) {
    for (const w of s.windows) {
      if (w.bundle !== bundle) continue;
      items.push({ id: `window:${s.index}:${w.id}`, title: w.title?.trim() || "Untitled", detail: s.active ? null : nameOf(s.index), window: w, space: s.index });
    }
  }
  if (!spaces.length) {
    for (const w of windows) {
      if (w.bundle !== bundle) continue;
      items.push({ id: `window:${w.id}`, title: w.title?.trim() || "Untitled", detail: w.minimized ? "Minimized" : null, window: w, space: null });
    }
  }
  if (!running) items.push({ id: "open", title: `Open ${name}` });
  items.push(pinned.includes(bundle) ? { id: "unpin", title: "Unpin Application" } : { id: "pin", title: "Pin Application" });
  if (tile) items.push({ id: "tile", title: "Show as Tile" });
  items.push({ id: "reveal", title: "Show in Finder" });
  if (running) {
    items.push({ id: "hide", title: "Hide" });
    items.push({ id: "quit", title: "Quit" });
  }
  return items;
}

// What a pin or unpin does to the windows mod's settings: { set: { pinned } }
// when the list changes, else { set: {} }.
export function menuEffect(id, bundle, state) {
  const { pinned = [] } = state;
  const out = { set: {} };
  if (id === "pin" && !pinned.includes(bundle)) out.set.pinned = [...pinned, bundle];
  else if (id === "unpin" && pinned.includes(bundle)) out.set.pinned = pinned.filter((b) => b !== bundle);
  return out;
}

// The spaces provider's spaces, from what it shares under "spaces.current"
// (`current`); empty without one, or once its value is 3 s old (as
// mods/apps/apps.js decides).
export const SPACE_KEY = "spaces.current";
export function spacesFrom(current, now = Date.now()) {
  if (current == null || typeof current.index !== "number") return [];
  if (typeof current.at === "number" && now - current.at > 3000) return [];
  return Array.isArray(current.spaces) ? current.spaces : [];
}

// Whether a point is outside a rect (a press there closes the menu).
export function outside(r, p) {
  return p.x < r.x || p.x > r.x + r.width || p.y < r.y || p.y > r.y + r.height;
}

// The menu's rect on screen: where it opened (`at`), at the size it fitted
// (`size`), its top kept ("start") or its bottom ("end").
export function menuRect(at, size, fit, visible = null) {
  let y = fit === "end" ? at.y + at.height - size.height : at.y;
  // Then inside the screen's usable area (`visible`), as Managr moves the
  // window: one near an edge slides back on.
  if (visible) y = Math.min(Math.max(y, visible.y), visible.y + visible.height - size.height);
  return { x: at.x, y, width: size.width, height: size.height };
}

export const ROW = 28;
export const PAD = 6;
