// Pure logic for the app menu, testable in Node.

// What the menu offers for an app: its windows (click to bring one
// forward), Open when it isn't running, Pin or Unpin, Show as Tile (when it
// has a mod of its own), Show in Finder, then Hide and Quit while it runs.
// With a spaces provider, also: windows on other spaces say which, Show on
// All Spaces, and a move to each other space (which pins it there; not the
// space it's pinned to). `state` is { spaces (the provider's, each { index,
// name, active, windows }; empty without one), defs (the windows mod's
// spaces), pinned, allSpaces, tile (its own mod, or null), windows
// (Managr's own reader's, used without spaces) }.
export function menuItems(app, state) {
  // A tile (Managr's own window): only Close.
  if (app.tile) return [{ id: "close-tile", title: "Close" }];
  const { spaces = [], defs = [], pinned = [], allSpaces = [], tile = null, windows = [] } = state;
  const { bundle, name, running } = app;
  const spaced = spaces.length > 0;
  const nameOf = (i) => defs[i]?.name ?? (spaces.find((s) => s.index === i)?.name || `Space ${i + 1}`);
  const items = [];
  for (const s of spaces) {
    for (const w of s.windows) {
      if (w.bundle !== bundle) continue;
      items.push({ id: `window:${s.index}:${w.id}`, title: w.title?.trim() || "Untitled", detail: s.active ? null : nameOf(s.index), window: w, space: s.index });
    }
  }
  if (!spaced) {
    for (const w of windows) {
      if (w.bundle !== bundle) continue;
      items.push({ id: `window:${w.id}`, title: w.title?.trim() || "Untitled", detail: w.minimized ? "Minimized" : null, window: w, space: null });
    }
  }
  if (!running) items.push({ id: "open", title: `Open ${name}` });
  const assigned = spaced ? defs.findIndex((d) => (d.apps ?? []).includes(bundle)) : -1;
  const pinnedAll = pinned.includes(bundle);
  const isPinned = pinnedAll || assigned >= 0;
  const everywhere = pinnedAll || allSpaces.includes(bundle);
  items.push(isPinned ? { id: "unpin", title: "Unpin Application" } : { id: "pin", title: "Pin Application" });
  if (spaced) items.push({ id: "all-spaces", title: "Show on All Spaces", checked: everywhere });
  if (tile) items.push({ id: "tile", title: "Show as Tile" });
  for (const s of spaces) {
    if (s.active || s.index === assigned) continue;
    items.push({ id: `move:${s.index}`, title: `Move to ${nameOf(s.index)}` });
  }
  items.push({ id: "reveal", title: "Show in Finder" });
  if (running) {
    items.push({ id: "hide", title: "Hide" });
    items.push({ id: "quit", title: "Quit" });
  }
  return items;
}

// What a pin, unpin, all-spaces or move does to the windows mod's
// settings: { pinned, all_spaces, spaces } (the
// ones that change) and the windows to move ({ id, to }, by window server
// id). `active` is the current space's index. Without spaces (no
// provider: `state.spaces` empty), pinning is the rail's pinned apps only.
export function menuEffect(id, bundle, state, active) {
  const { spaces = [], defs = [], pinned = [], allSpaces = [] } = state;
  const out = { set: {}, moves: [] };
  const without = (list) => list.filter((b) => b !== bundle);
  if (!spaces.length) {
    if (id === "pin" && !pinned.includes(bundle)) out.set.pinned = [...pinned, bundle];
    else if (id === "unpin" && pinned.includes(bundle)) out.set.pinned = without(pinned);
    return out;
  }
  // Pinned to one space: its icon stays there, its windows go there.
  const assign = (to) => {
    out.set.spaces = defs.map((d, i) => ({ ...d, apps: i === to ? [...without(d.apps ?? []), bundle] : without(d.apps ?? []) }));
    for (const s of spaces) {
      if (s.index === to) continue;
      for (const w of s.windows) if (w.bundle === bundle && w.id != null) out.moves.push({ id: w.id, to });
    }
  };
  const unassign = () => {
    out.set.spaces = defs.map((d) => ({ ...d, apps: without(d.apps ?? []) }));
  };
  const assigned = defs.findIndex((d) => (d.apps ?? []).includes(bundle));
  const pinnedAll = pinned.includes(bundle);
  if (id === "pin") {
    if (allSpaces.includes(bundle)) {
      out.set.all_spaces = without(allSpaces);
      out.set.pinned = [...pinned, bundle];
    } else assign(active);
  } else if (id === "unpin") {
    if (pinnedAll) {
      out.set.pinned = without(pinned);
      if (!allSpaces.includes(bundle)) out.set.all_spaces = [...allSpaces, bundle];
    } else if (assigned >= 0) unassign();
  } else if (id === "all-spaces") {
    const on = !(pinnedAll || allSpaces.includes(bundle));
    if (on && assigned >= 0) {
      unassign();
      out.set.pinned = [...pinned, bundle];
    } else if (on && !pinnedAll) {
      out.set.all_spaces = [...allSpaces, bundle];
    } else if (!on && pinnedAll) {
      out.set.pinned = without(pinned);
      assign(active);
    } else if (!on) {
      out.set.all_spaces = without(allSpaces);
    }
  } else if (id.startsWith("move:")) {
    assign(Number(id.slice(5)));
  }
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
