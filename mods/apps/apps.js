// Pure logic for the app container, testable in Node.

// Managr's own bundle id. A tile runs as an app of its own
// (`dev.irrg.managr.tile.<id>`, in ~/Applications/Managr for a launchable
// mod): that's an app here like any other, with its mod's icon in its
// bundle, kept by that id. Only a tile that couldn't get its app runs as
// Managr itself; Managr's windows are those tiles, named by their title
// (`tileOf`), never an app.
export const MANAGR = "dev.irrg.managr";

// The "here" provider. A mod that knows spaces (a spaces provider you add,
// such as a Rift mod; none ships with 0.1) shares the space shown under SPACE_KEY: { index,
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

// Bundle id patterns, as in routes: ignoring case, `*` any run of
// characters ("com.adobe.*"). A pattern without `*` is an exact id.
export const isGlob = (pattern) => typeof pattern === "string" && pattern.includes("*");
export function matches(pattern, bundle) {
  if (typeof pattern !== "string" || typeof bundle !== "string" || !pattern) return false;
  const p = pattern.toLowerCase();
  const b = bundle.toLowerCase();
  if (!p.includes("*")) return p === b;
  const escape = (x) => x.replace(/[.+?^$()|[\]{}\\]/g, (c) => `\\${c}`);
  const re = new RegExp(`^${p.split("*").map(escape).join(".*")}$`);
  return re.test(b);
}
export const claimedBy = (patterns, bundle) => (Array.isArray(patterns) ? patterns : []).some((p) => matches(p, bundle));

// The apps a container shows, by what it holds:
// - "kept" (or "pinned"): a section's kept list (`keep.apps`), in order:
//   an exact id shows whether running or not, a pattern ("com.adobe.*")
//   every running app it matches. An app an earlier section claims
//   (`keep.claimed`, their lists' patterns) or an exact id further on in
//   this list claims isn't shown here; each shows once
// - "space": the apps here (`where.here`, from hereFrom()): with a spaces
//   provider, those with windows here and running ones with no windows
//   anywhere; without one (0.1 ships none), every running app with a
//   window. Never one a kept list claims (`keep.claimed`: every list's)
// - "unpinned": running apps no list claims
// - "running": every running app
// `keep` may be a plain list: the kept list for "kept", the claimed
// patterns otherwise.
export function appsFor(holds, running, keep, badges, iconOf, where = {}) {
  const shown = running.filter((a) => !a.helper && a.bundle !== MANAGR);
  const byBundle = new Map(shown.map((a) => [a.bundle.toLowerCase(), a]));
  const absent = (b) => ({ bundle: b, name: b.split(".").pop(), icon: iconOf(b), running: false, active: false, hidden: false });
  const kept = holds === "kept" || holds === "pinned";
  const list0 = Array.isArray(keep) ? (kept ? keep : []) : (keep?.apps ?? []);
  const claimed = Array.isArray(keep) ? (kept ? [] : keep) : (keep?.claimed ?? []);
  let list;
  if (kept) {
    const entries = (Array.isArray(list0) ? list0 : []).filter((p) => typeof p === "string" && p);
    const exact = entries.filter((p) => !isGlob(p));
    const seen = new Set();
    list = [];
    const add = (a) => {
      const k = a.bundle.toLowerCase();
      if (seen.has(k) || claimedBy(claimed, a.bundle)) return;
      seen.add(k);
      list.push(a);
    };
    for (const p of entries) {
      if (!isGlob(p)) add(byBundle.get(p.toLowerCase()) ?? absent(p));
      // A pattern: the running apps it matches that no exact id in this
      // list places.
      else for (const a of shown) if (matches(p, a.bundle) && !claimedBy(exact, a.bundle)) add(a);
    }
  } else if (holds === "space") {
    const here = where.here ?? hereFrom(null, []);
    const seen = new Set();
    list = [];
    const add = (a) => {
      if (!a || claimedBy(claimed, a.bundle) || seen.has(a.bundle)) return;
      seen.add(a.bundle);
      list.push(a);
    };
    for (const w of here.windows) {
      // Managr's own windows here are tiles run as Managr (their app
      // couldn't be made), listed among the apps (`tileOf` names their
      // mod). Tiles in apps of their own come through as apps, below.
      if (w.bundle === MANAGR) {
        const tile = where.tileOf?.(w.title);
        if (tile) add({ tile: true, bundle: `tile:${tile.name}`, name: tile.title, icon: tile.icon, window: w, running: true, active: Boolean(w.focused) });
        continue;
      }
      if (w.bundle) add(byBundle.get(w.bundle.toLowerCase()));
    }
    // Apps whose windows the reader hasn't seen (yet).
    for (const b of here.apps) add(byBundle.get(String(b).toLowerCase()));
    // With spaces, apps with no windows anywhere show on every space.
    if (here.spaces) {
      const withWindows = new Set([...here.apps, ...here.elsewhere]);
      for (const a of shown) if (!withWindows.has(a.bundle)) add(a);
    }
  } else if (holds === "unpinned") {
    list = shown.filter((a) => !claimedBy(claimed, a.bundle));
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
export function menuFrame(anchor, side = "left", width = MENU_WIDTH) {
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
export const POP_WIDTH = 276;
export function popFrame(anchor, side = "left", width = POP_WIDTH) {
  // Beside a side rail, centered on the row; the window keeps that middle
  // as it fits its content, moving to stay on the screen ("center").
  const middle = Math.round(anchor.y + anchor.height / 2 - 30);
  if (side === "right") return { frame: { x: anchor.x - 10 - width, y: middle, width, height: 60 }, fit: "center" };
  if (side === "bottom") return { frame: { x: anchor.x - 8, y: anchor.y - 10 - 60, width, height: 60 }, fit: "end" };
  return { frame: { x: anchor.x + anchor.width + 10, y: middle, width, height: 60 }, fit: "center" };
}

// An app's badge: how many signals want you in it
// (urgent if any is high), else none.
export function badgeFor(bundle, signals) {
  const mine = signals.filter((s) => s.app === bundle);
  if (mine.length) return { text: String(mine.length), urgent: mine.some((s) => s.urgency === "high") };
  return null;
}

// Where the running dot (`dot` across, the theme's rail.dot) sits around an
// icon (40 pt unless given): on the rail's outer edge (toward the screen's
// edge), centered along the icon, as the Dock does. As
// { top | bottom | left | right } offsets in points.
export function dotPlace(side, icon = 40, dot = 4) {
  const mid = icon / 2 - dot / 2;
  // round(icon × 0.15) in from the rail's edge,
  // the icon centered in a rail round(icon × 1.55) thick.
  const out = Math.round(icon * 0.15) - (Math.round(icon * 1.55) - icon) / 2;
  if (side === "left") return { left: out, top: mid };
  if (side === "right") return { right: out, top: mid };
  return { bottom: -5, left: mid };
}

// The shape macOS draws app icons in, inside an icon's box of `icon`
// points: its side, corner radius and inset (Apple's icon grid: 80% of the
// box, a tenth in from each edge). The icon size is a setting, not a token,
// so these scale with it.
export function iconShape(icon) {
  return { size: icon * 0.8, radius: icon * 0.175, inset: icon * 0.1 };
}

// Space between icons, as in the Dock: 2 at the standard 40 pt. App icons
// carry their own clear margin (iconShape's inset), so this is the gap
// between their boxes, not their shapes. mods/rail/rail.js's gap() is the
// same.
export const iconGap = (icon) => Math.round(icon / 20);

// The props a mod gets in an app's place on the rail (the rail's
// `routes`): its box and the app icon's shape
// inside it.
export function routedProps(icon, bundle, name) {
  return {
    place: "rail",
    size: "icon",
    width: icon,
    height: icon,
    icon: iconShape(icon),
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

// Sections' kept lists, and what dragging and Keep in Rail write.
//
// `source` is where the lists live: { sections, pinned }. `sections` is
// the rail's `sections` setting as written, when it's set (sectionsSet);
// null without it, and then the windows mod's `pinned` is section 0's
// list (the default rail, built from the old settings). Lists are by the
// section's index in `sections`; null for a section that isn't apps.

// Whether the rail's `sections` setting is in use: a list with something
// in it. As mods/rail/rail.js decides (test/sections.test.js checks).
export const sectionsSet = (raw) => Array.isArray(raw) && raw.length > 0;

// The source from the two settings, as read.
export function keptSource(rawSections, pinned) {
  return { sections: sectionsSet(rawSections) ? rawSections : null, pinned: Array.isArray(pinned) ? pinned : [] };
}

// A section's kept list as written: `{ apps }` (with or without
// `running`), or `{ mod: "apps", props: { apps } }`; null for any other.
export function keptOf(entry) {
  if (!entry || typeof entry !== "object" || Array.isArray(entry)) return null;
  if (typeof entry.mod === "string") return entry.mod === "apps" ? (Array.isArray(entry.props?.apps) ? entry.props.apps : []) : null;
  if ("apps" in entry || entry.running === true) return Array.isArray(entry.apps) ? entry.apps : [];
  return null;
}

// The entry with its kept list replaced, in the shape it was written in.
export function withKept(entry, list) {
  if (typeof entry.mod === "string") return { ...entry, props: { ...(entry.props ?? {}), apps: list } };
  return { ...entry, apps: list };
}

export function keptLists(source) {
  if (!source.sections) return [[...source.pinned]];
  return source.sections.map((e) => {
    const l = keptOf(e);
    return l ? l.filter((p) => typeof p === "string" && p) : null;
  });
}

// The first section whose list claims `bundle` (an exact id or a
// pattern), or -1: where it shows.
export function firstClaimer(lists, bundle) {
  return lists.findIndex((l) => Array.isArray(l) && claimedBy(l, bundle));
}

// The list without `bundle`'s exact entries (a pattern stays).
export const removed = (list, bundle) => list.filter((p) => isGlob(p) || !matches(p, bundle));

// The list with `bundle` dropped at gap `slot` among the apps shown
// (`shown`, the dragged one left out): before the entry that places the
// app now in that gap (its exact id, else the pattern that matches it),
// or last.
export function placeAt(list, bundle, slot, shown) {
  const rest = removed(list, bundle);
  if (!Array.isArray(shown)) return inserted(rest, bundle, slot);
  const others = shown.filter((b) => !matches(b, bundle));
  const at = others[slot];
  if (at !== undefined) {
    let i = rest.findIndex((p) => !isGlob(p) && matches(p, at));
    if (i < 0) i = rest.findIndex((p) => isGlob(p) && matches(p, at));
    if (i >= 0) return [...rest.slice(0, i), bundle, ...rest.slice(i)];
  }
  return [...rest, bundle];
}

// The settings writes that take `source` to `lists`: [{ block, key,
// value }], none when nothing changed. Sections keep the shape they were
// written in, and only their lists change.
export function keptWrites(source, lists) {
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  if (!source.sections) return same(lists[0], source.pinned) ? [] : [{ block: "windows", key: "pinned", value: lists[0] }];
  let changed = false;
  const value = source.sections.map((e, i) => {
    const raw = keptOf(e);
    const before = raw && raw.filter((p) => typeof p === "string" && p);
    if (!before || !lists[i] || same(before, lists[i])) return e;
    changed = true;
    return withKept(e, lists[i]);
  });
  return changed ? [{ block: "rail", key: "sections", value }] : [];
}

// What letting go of a dragged app does: { lists, order } (the new kept
// lists, and whether the running apps' order is saved), or null when it
// goes back. `drag` is { bundle, section, holds, out }; `drop` (null when
// let go off the rail) { section, holds, slot, shown }. Into a kept list:
// moved there, out of the one it came from (its exact id; a pattern still
// claiming it from an earlier section sends it back). Into the running
// apps: out of its list, unless a pattern still claims it; their order
// saved. Out past the rail's inner edge: out of its list.
export function dropPlan(source, drag, drop) {
  const bundle = drag.bundle;
  const lists = keptLists(source).map((l) => (l ? [...l] : l));
  const from = drag.holds === "kept" ? drag.section : null;
  if (!drop) {
    if (!drag.out || from == null || !lists[from]) return null;
    lists[from] = removed(lists[from], bundle);
    return { lists, order: false };
  }
  // A tile can't be kept: it only reorders among the running apps.
  if (bundle.startsWith("tile:")) return drop.holds === "kept" ? null : { lists, order: true };
  if (drop.holds === "kept") {
    if (!lists[drop.section]) return null;
    if (from != null && lists[from]) lists[from] = removed(lists[from], bundle);
    lists[drop.section] = placeAt(lists[drop.section], bundle, drop.slot, drop.shown);
    return firstClaimer(lists, bundle) === drop.section ? { lists, order: false } : null;
  }
  if (from != null && lists[from]) {
    const off = lists.map((l, i) => (i === from ? removed(l, bundle) : l));
    if (firstClaimer(off, bundle) < 0) return { lists: off, order: true };
  }
  return { lists, order: true };
}

// What section `section`'s apps mod holding `holds` shows, read from
// `source` as it is now: { apps, claimed } (its list and the earlier
// sections' patterns, for "kept"; every section's, for the running apps),
// or null when that section isn't apps. As the rail's resolveSections
// passes them, without waiting for the rail to draw again.
export function liveKeep(source, section, holds) {
  const lists = keptLists(source);
  if (!lists[section]) return null;
  const all = lists.flatMap((l) => l ?? []);
  if (holds === "kept") return { apps: lists[section], claimed: lists.slice(0, section).flatMap((l) => l ?? []) };
  return { apps: [], claimed: all };
}

// Whether `bundle` is in section `section`'s list by its exact id (what
// dragging it out or Remove from Rail takes away).
export function keptExactly(source, section, bundle) {
  const list = keptLists(source)[section];
  return Boolean(list?.some((p) => !isGlob(p) && matches(p, bundle)));
}

// The app menu's Keep in Rail or Remove from Rail for an app in section
// `section`'s kept apps (`holds` "kept") or its running ones ("space"):
// { id: "keep" | "remove", edit: { block, key, value } }, or null (a
// tile, or an app kept by a pattern, which only editing it changes).
export function keepItem(source, section, holds, bundle) {
  if (typeof bundle !== "string" || bundle.startsWith("tile:")) return null;
  const lists = keptLists(source);
  const list = lists[section];
  if (!list) return null;
  let id;
  let next;
  if (holds === "kept") {
    if (!list.some((p) => !isGlob(p) && matches(p, bundle))) return null;
    id = "remove";
    next = removed(list, bundle);
  } else {
    id = "keep";
    next = [...removed(list, bundle), bundle];
  }
  const [edit] = keptWrites(source, lists.map((l, i) => (i === section ? next : l)));
  return edit ? { id, edit } : null;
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
  // Failed: shown, but it isn't something that wants you (alert never
  // means an error).
  if (live.includes("error")) return { icon: "circle-x", urgent: false, failed: true };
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
