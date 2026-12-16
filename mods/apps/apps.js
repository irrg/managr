// Pure logic for the app container, testable in Node.

// The apps a container shows, by what it holds:
// - "pinned": the pinned bundles, in order, running or not; then apps shown
//   on every space (`all_spaces`) while they run
// - "space": this space's apps: those pinned to it (running or not), those
//   with windows here, and running ones with no windows that were last used
//   here (`lastSpaces`); never ones shown above
// - "unpinned": running apps that aren't pinned
// - "running": every running app
// Helpers (no Dock icon) never show. Each gets the Dock's badge for it,
// matched by name as the Dock titles its items. `where` is { spaces (the
// window engine's), spaceApps (the windows mod's spaces' apps), allSpaces,
// lastSpaces }, needed for "pinned" and "space".
// Managr's own bundle id: its windows are tiles, not an app.
export const MANAGR = "dev.irrg.managr";

export function appsFor(holds, running, pinned, badges, iconOf, where = {}) {
  const shown = running.filter((a) => !a.helper && a.bundle !== MANAGR);
  const byBundle = new Map(shown.map((a) => [a.bundle, a]));
  const absent = (b) => ({ bundle: b, name: b.split(".").pop(), icon: iconOf(b), running: false, active: false, hidden: false });
  const allSpaces = (where.allSpaces ?? []).filter((b) => byBundle.has(b) && !pinned.includes(b));
  let list;
  if (holds === "pinned") {
    list = [...pinned.map((b) => byBundle.get(b) ?? absent(b)), ...allSpaces.map((b) => byBundle.get(b))];
  } else if (holds === "space") {
    const above = new Set([...pinned, ...(where.allSpaces ?? [])]);
    const spaces = where.spaces ?? [];
    const active = spaces.find((s) => s.is_active);
    const index = active?.index ?? 0;
    const seen = new Set();
    list = [];
    const add = (a) => {
      if (!a || above.has(a.bundle) || seen.has(a.bundle)) return;
      seen.add(a.bundle);
      list.push(a);
    };
    for (const b of (where.spaceApps ?? [])[index] ?? []) add(byBundle.get(b) ?? absent(b));
    for (const w of active?.windows ?? []) {
      // Managr's own windows here are tiles, listed among the apps
      // (`tileOf` names their mod).
      if (w.bundle_id === MANAGR) {
        const tile = where.tileOf?.(w.title);
        if (tile) add({ tile: true, bundle: `tile:${tile.name}`, name: tile.title, icon: tile.icon, window: w, running: true, active: w.is_focused });
        continue;
      }
      if (w.bundle_id) add(byBundle.get(w.bundle_id));
    }
    const withWindows = new Set(spaces.flatMap((s) => s.windows.map((w) => w.bundle_id)));
    const last = where.lastSpaces ?? {};
    for (const a of shown) if (!withWindows.has(a.bundle) && (last[a.bundle] ?? index) === index) add(a);
  } else if (holds === "unpinned") {
    const set = new Set(pinned);
    list = shown.filter((a) => !set.has(a.bundle));
  } else {
    list = shown;
  }
  const badge = new Map(badges.map((b) => [b.name, b.badge]));
  return list.map((a) => ({ running: true, ...a, badge: badge.get(a.name) ?? null }));
}

// Where an app's right-click menu opens, toward the screen's middle, and
// which end stays put as it fits its rows (openSurface's `fit`): beside the
// icon on a side rail (top aligned, growing down), above it on the bottom
// (growing up).
export const MENU_WIDTH = 220;
export function menuFrame(anchor, side = "left") {
  const width = MENU_WIDTH;
  if (side === "right") return { frame: { x: anchor.x - 6 - width, y: anchor.y, width, height: 40 }, fit: "start" };
  if (side === "bottom") return { frame: { x: anchor.x, y: anchor.y - 6 - 40, width, height: 40 }, fit: "end" };
  return { frame: { x: anchor.x + anchor.width + 6, y: anchor.y, width, height: 40 }, fit: "start" };
}

// What clicking an app does: its window here
// comes forward; else a pinned app's window from another space is brought
// here, an unpinned one's space is switched to; with no window, the app
// opens (or reopens, which opens a window). Steps: { focus: window,
// switchTo?: index } | { bring: window, to: index } | { open: bundle }.
export function clickPlan(bundle, spaces = [], pinned = false) {
  const active = spaces.find((s) => s.is_active);
  const mine = (w) => w.bundle_id === bundle;
  const here = active?.windows.find(mine);
  if (here) return { focus: here };
  for (const s of spaces) {
    const w = s.windows.find(mine);
    if (!w) continue;
    if (pinned && w.window_server_id != null && active) return { bring: w, to: active.index };
    return { focus: w, switchTo: s.index };
  }
  return { open: bundle };
}

// Where an app's popover opens, toward the screen's middle, and which end
// stays put as it fits what it shows (openSurface's `fit`): beside the
// icon on a side rail, its top a little above the icon's ("start": it
// grows down); above the icon on the bottom ("end": it grows up).
export const POP_WIDTH = 300;
export function popFrame(anchor, side = "left") {
  // Beside a side rail, centered on the row; the window keeps that middle
  // as it fits its content, moving to stay on the screen ("center").
  const middle = Math.round(anchor.y + anchor.height / 2 - 30);
  if (side === "right") return { frame: { x: anchor.x - 10 - POP_WIDTH, y: middle, width: POP_WIDTH, height: 60 }, fit: "center" };
  if (side === "bottom") return { frame: { x: anchor.x - 8, y: anchor.y - 10 - 60, width: POP_WIDTH, height: 60 }, fit: "end" };
  return { frame: { x: anchor.x + anchor.width + 10, y: middle, width: POP_WIDTH, height: 60 }, fit: "center" };
}

// An app's badge: how many signals want you in it
// (urgent if any is high), else none.
export function badgeFor(bundle, signals) {
  const mine = signals.filter((s) => s.app === bundle);
  if (mine.length) return { text: String(mine.length), urgent: mine.some((s) => s.urgency === "high") };
  return null;
}

// Where the running dot sits around an icon (40 pt unless given): on the rail's outer
// edge (toward the screen's edge), centered along the icon, as the Dock
// does. As { top | bottom | left | right } offsets in points.
export function dotPlace(side, icon = 40) {
  const mid = icon / 2 - 2;
  // As the Rust Rail had it: round(icon × 0.15) in from the rail's edge,
  // the icon centered in a rail round(icon × 1.55) thick.
  const out = Math.round(icon * 0.15) - (Math.round(icon * 1.55) - icon) / 2;
  if (side === "left") return { left: out, top: mid };
  if (side === "right") return { right: out, top: mid };
  return { bottom: -5, left: mid };
}

// The props a mod gets in an app's place on the rail (the rail's
// `routes`): its box and the app icon's shape
// inside it.
export function routedProps(icon, bundle, name) {
  return {
    place: "rail",
    size: "icon",
    width: icon,
    height: icon,
    icon: { size: icon * 0.8, radius: icon * 0.175, inset: icon * 0.1 },
    app: bundle,
    name,
  };
}

// Dragging apps (the order is kept by appOrder()).

// How far past the rail's inner edge a dragged app counts as out of it
// (letting go of a pinned one there removes it).
export const OUT_BY = 24;

// Whether pointer `p` is out of the rail (its screen `frame`), past its
// inner edge toward the screen's middle.
export function draggedOut(frame, side, p) {
  if (!frame) return false;
  if (side === "bottom") return p.y < frame.y - OUT_BY;
  if (side === "right") return p.x < frame.x - OUT_BY;
  return p.x > frame.x + frame.width + OUT_BY;
}

// The gap a dragged app would land in, `offset` along a group of `shown`
// apps (the dragged one left out) `pitch` apart: from 0 to `shown`.
export function dropSlot(offset, pitch, shown) {
  return Math.min(shown, Math.max(0, Math.round(offset / pitch)));
}

// The pinned list with `bundle` dropped at `index` (wherever it was).
export function inserted(pinned, bundle, index) {
  const rest = pinned.filter((b) => b !== bundle);
  rest.splice(Math.min(index, rest.length), 0, bundle);
  return rest;
}

// The saved order after dropping `bundle` at `index` among the apps shown
// (`shown`, without the dragged one); saved ones not shown here keep their
// places after them.
export function reordered(order, shown, bundle, index) {
  const front = shown.filter((b) => b !== bundle);
  front.splice(Math.min(index, front.length), 0, bundle);
  return [...front, ...order.filter((b) => !front.includes(b))];
}

// Apps in the saved order; ones not in it keep theirs, after.
export function sortByOrder(list, order) {
  const rank = (a) => {
    const i = order.indexOf(a.bundle);
    return i < 0 ? Infinity : i;
  };
  return list.map((a, i) => [a, i]).sort((x, y) => rank(x[0]) - rank(y[0]) || x[1] - y[1]).map(([a]) => a);
}

// Herdr's badge, from its agents: the most pressing state among them
// (blocked, an error, working); else none.
export function herdrBadge(agents = []) {
  const live = agents.filter((a) => a.is_agent).map((a) => a.activity);
  if (live.includes("blocked")) return { icon: "circle-alert", urgent: true };
  if (live.includes("error")) return { icon: "circle-x", urgent: true };
  if (live.includes("working")) return { icon: "loader", urgent: false };
  return null;
}

// An app's initials, for one with no icon: the first letters of its first
// two words.
export function initials(name = "") {
  const words = name.split(/[\s.\-_]+/).filter(Boolean);
  return words.slice(0, 2).map((w) => w[0].toUpperCase()).join("") || "?";
}

// How long apps take to come and go in "this space" (switching spaces,
// launching, quitting), in ms.
export const MOTION_MS = 160;

// A fresh record of what was drawn, for inMotion().
export const motionState = () => ({ shown: null, apps: new Map(), leaving: [], entering: new Set() });

// The rows to draw as the apps in `list` change, with `state` kept between
// frames: { app, phase } for each, phase "open", "enter" (drawn closed this
// frame, opening the next, so it grows in) or "leave" (closing, kept where
// it was until `until`). Nothing moves the first time.
export function inMotion(state, list, now, ms = MOTION_MS) {
  const keys = list.map((a) => a.bundle);
  if (state.shown === null) {
    state.shown = keys;
    for (const a of list) state.apps.set(a.bundle, a);
    return list.map((app) => ({ app, phase: "open" }));
  }
  // Gone since the last frame: leaving from where they were.
  state.shown.forEach((b, index) => {
    if (!keys.includes(b) && !state.leaving.some((l) => l.app.bundle === b) && state.apps.has(b)) {
      state.leaving.push({ app: state.apps.get(b), index, until: now + ms });
    }
  });
  // Back before it finished leaving (it opens again from where it is), or
  // done leaving: no longer leaving.
  const returning = new Set(state.leaving.filter((l) => keys.includes(l.app.bundle)).map((l) => l.app.bundle));
  state.leaving = state.leaving.filter((l) => !keys.includes(l.app.bundle) && l.until > now);
  // New since: drawn closed once.
  for (const b of keys) if (!state.shown.includes(b) && !returning.has(b)) state.entering.add(b);
  const rows = list.map((app) => ({ app, phase: state.entering.has(app.bundle) ? "enter" : "open" }));
  for (const l of [...state.leaving].sort((a, b) => a.index - b.index)) rows.splice(Math.min(l.index, rows.length), 0, { app: l.app, phase: "leave" });
  state.shown = keys;
  for (const a of list) state.apps.set(a.bundle, a);
  return rows;
}

// Whether `state` needs another frame: entering rows to open, or leaving
// ones to drop. Opens the entering ones (they draw open next frame).
export function motionTick(state, now) {
  let again = false;
  if (state.entering.size) {
    state.entering.clear();
    again = true;
  }
  if (state.leaving.some((l) => l.until <= now)) again = true;
  return again;
}
