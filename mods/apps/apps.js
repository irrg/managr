// Pure logic for the app container, testable in Node.

// The apps a container shows, by what it holds:
// - "pinned": the pinned bundles, in order, running or not; then apps shown
//   on every space (`all_spaces`) while they run
// - "space": the apps here (`where.here`, from hereFrom()): with a spaces
//   provider, those pinned to this space (running or not), those with
//   windows here, and running ones with no windows that were last used here
//   (`lastSpaces`); without one, every running app with a window. Never
//   ones shown above
// - "unpinned": running apps that aren't pinned
// - "running": every running app
// Helpers (no Dock icon) never show. Each gets the Dock's badge for it,
// matched by name as the Dock titles its items. `where` is { here
// (hereFrom()), spaceApps (the windows mod's spaces' apps), allSpaces,
// lastSpaces, tileOf }, needed for "pinned" and "space".
// Managr's own bundle id: its windows are tiles, not an app.
export const MANAGR = "dev.irrg.managr";

// The "here" provider. A mod that knows spaces (the spaces mod, today from
// the window engine) shares the space shown under SPACE_KEY: { index,
// name, apps (bundle ids with windows there, in order), windows (their
// window server ids), elsewhere (bundle ids with windows only on other
// spaces), at (Date.now() when shared) }, at least every second while it
// runs. A value older than STALE_MS is ignored (its mod was switched off).
export const SPACE_KEY = "spaces.current";
export const STALE_MS = 3000;

// What's here, from that shared value (`current`) and Managr's own window
// reader (`windows`, windows()): { spaces (whether a provider said), index,
// apps (bundle ids, in order), windows (reader windows here, in order),
// elsewhere, list (the provider's spaces, each { index, name, active,
// windows }) }. Without a provider: every app with a standard window, and
// no spaces at all.
export function hereFrom(current, windows = [], now = Date.now()) {
  const fresh = current != null && typeof current.index === "number" && !(typeof current.at === "number" && now - current.at > STALE_MS);
  if (fresh) {
    const byId = new Map(windows.map((w) => [w.id, w]));
    return {
      spaces: true,
      index: current.index,
      apps: current.apps ?? [],
      windows: (current.windows ?? []).map((id) => byId.get(id)).filter(Boolean),
      elsewhere: current.elsewhere ?? [],
      list: Array.isArray(current.spaces) ? current.spaces : [],
    };
  }
  const apps = [];
  for (const w of windows) if (w.bundle && !apps.includes(w.bundle)) apps.push(w.bundle);
  return { spaces: false, index: 0, apps, windows, elsewhere: [], list: [] };
}

// What redraws "here": the space, its apps, and its windows' focus and
// titles (a tile's name is its title).
export function hereKey(here) {
  return JSON.stringify([here.spaces, here.index, here.apps, here.elsewhere, here.windows.map((w) => [w.id, w.bundle, w.focused, w.bundle === MANAGR ? w.title : null])]);
}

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
    const here = where.here ?? hereFrom(null, []);
    const index = here.index;
    const seen = new Set();
    list = [];
    const add = (a) => {
      if (!a || above.has(a.bundle) || seen.has(a.bundle)) return;
      seen.add(a.bundle);
      list.push(a);
    };
    // Apps pinned to a space, and where windowless ones were last used,
    // mean something only with spaces.
    if (here.spaces) for (const b of (where.spaceApps ?? [])[index] ?? []) add(byBundle.get(b) ?? absent(b));
    for (const w of here.windows) {
      // Managr's own windows here are tiles, listed among the apps
      // (`tileOf` names their mod).
      if (w.bundle === MANAGR) {
        const tile = where.tileOf?.(w.title);
        if (tile) add({ tile: true, bundle: `tile:${tile.name}`, name: tile.title, icon: tile.icon, window: w, running: true, active: Boolean(w.focused) });
        continue;
      }
      if (w.bundle) add(byBundle.get(w.bundle));
    }
    // Apps whose windows the reader hasn't seen (yet).
    for (const b of here.apps) add(byBundle.get(b));
    if (here.spaces) {
      const withWindows = new Set([...here.apps, ...here.elsewhere]);
      const last = where.lastSpaces ?? {};
      for (const a of shown) if (!withWindows.has(a.bundle) && (last[a.bundle] ?? index) === index) add(a);
    }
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
// here, an unpinned one's space is shown; with no window, the app opens (or
// reopens, which opens a window). `spaces` is the spaces provider's list
// (hereFrom()'s `list`), its windows as windows() has them; through it:
// { focus: window id, switchTo?: index } | { bring: window id, to: index }.
// Without a provider, from Managr's own reader (`windows`): its focused
// window, else one not minimized, else any, is raised ({ raise: window });
// else { open: bundle }.
export function clickPlan(bundle, spaces = [], pinned = false, windows = []) {
  if (!spaces.length) {
    const mine = windows.filter((w) => w.bundle === bundle);
    const w = mine.find((x) => x.focused) ?? mine.find((x) => !x.minimized) ?? mine[0];
    return w ? { raise: w } : { open: bundle };
  }
  const active = spaces.find((s) => s.active);
  const mine = (w) => w.bundle === bundle;
  const here = active?.windows.find(mine);
  if (here) return { focus: here.id };
  for (const s of spaces) {
    const w = s.windows.find(mine);
    if (!w) continue;
    if (pinned && active) return { bring: w.id, to: active.index };
    return { focus: w.id, switchTo: s.index };
  }
  return { open: bundle };
}

// Where an app's popover opens, toward the screen's middle, and which end
// stays put as it fits what it shows (openSurface's `fit`): beside the
// icon on a side rail, centered on it ("center": it grows both ways);
// above the icon on the bottom ("end": it grows up).
// Mods can't import each other, so mods/rail/rail.js has a copy: the two
// must match (test/pop-frame.test.js checks).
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
  // round(icon × 0.15) in from the rail's edge,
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

// How long apps new to "this space" take to fade in (switching spaces,
// launching), in ms.
export const MOTION_MS = 120;

// A fresh record of what was drawn, for inMotion().
export const motionState = () => ({ shown: null, entering: new Set() });

// The rows to draw as the apps in `list` change, with `state` kept between
// frames: { app, phase } for each, phase "open" or "enter" (drawn clear
// this frame, fading in from the next). Apps that went are just gone, and
// nothing slides: the rest move once, at the switch. Nothing fades the
// first time.
export function inMotion(state, list) {
  const keys = list.map((a) => a.bundle);
  if (state.shown !== null) for (const b of keys) if (!state.shown.includes(b)) state.entering.add(b);
  state.shown = keys;
  return list.map((app) => ({ app, phase: state.entering.has(app.bundle) ? "enter" : "open" }));
}

// Whether `state` needs another frame (entering rows to fade in), opening
// them for it.
export function motionTick(state) {
  if (!state.entering.size) return false;
  state.entering.clear();
  return true;
}
