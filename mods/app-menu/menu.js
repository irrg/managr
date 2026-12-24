// Pure logic for the app menu, testable in Node.

// What the menu offers for an app: its windows (click to bring one
// forward), Open when it isn't running, Keep in Rail or Remove from Rail
// (`app.keep`, from the apps mod: which the app's section offers, and the
// setting it writes; none for an app kept by a pattern), Show as Tile
// (when it has a mod of its own), Show in Finder, then Hide and Quit while
// it runs.
// With a spaces provider (a mod you add; none ships with 0.1), its windows
// come from the provider and those on other spaces say which. `state` is
// { spaces (the provider's, each { index, name, active, windows }; empty
// without one), tile (its own mod, or null), windows (Managr's own
// reader's, used without spaces) }.
export function menuItems(app, state) {
  // The rail's own menu, outside its apps (`app.section`, from the rail):
  // Add Section, and Remove Section where it offers it.
  if (app.section) return sectionItems(app.section);
  // A tile (Managr's own window): only Close.
  if (app.tile) return [{ id: "close-tile", title: "Close" }];
  const { spaces = [], tile = null, windows = [] } = state;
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
  const keep = app.keep;
  if (keep?.edit && (keep.id === "keep" || keep.id === "remove")) items.push({ id: keep.id, title: keep.id === "keep" ? "Keep in Rail" : "Remove from Rail" });
  if (tile) items.push({ id: "tile", title: "Show as Tile" });
  items.push({ id: "reveal", title: "Show in Finder" });
  if (running) {
    items.push({ id: "hide", title: "Hide" });
    items.push({ id: "quit", title: "Quit" });
  }
  return items;
}

// What Keep in Rail or Remove from Rail writes: the edit the apps mod
// worked out for the app's section ({ block, key, value }), or null.
export function menuEffect(id, keep) {
  if (!keep?.edit || keep.id !== id) return null;
  const { block, key, value } = keep.edit;
  return typeof block === "string" && typeof key === "string" ? { block, key, value } : null;
}

// The rail's section menu: { add, remove } from the rail, each the
// settings write it makes or null, and on an item, `open` (the item's
// mod, when it opens as a window) or null.
const isEdit = (e) => Boolean(e) && typeof e.block === "string" && typeof e.key === "string";
export function sectionItems(section) {
  const items = [];
  // On a rail item that opens as a window (the rail decides: `open`, its name).
  if (typeof section?.open === "string" && section.open) items.push({ id: "open-window", title: "Open as Window" });
  if (isEdit(section?.add)) items.push({ id: "add-section", title: "Add Section" });
  if (isEdit(section?.remove)) items.push({ id: "remove-section", title: "Remove Section" });
  return items;
}

// What Add Section or Remove Section writes, or null.
export function sectionEffect(id, section) {
  const e = id === "add-section" ? section?.add : id === "remove-section" ? section?.remove : null;
  return isEdit(e) ? { block: e.block, key: e.key, value: e.value } : null;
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

