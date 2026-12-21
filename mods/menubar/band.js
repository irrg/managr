// Pure logic for the Menu Bar mod's band in the rail: tested in Node
// (test/menubar-widget.test.js).

// An item's id is "bundle|identifier|n", n counting items with the same
// pair left to right. Its key in `keep` drops n for the first of them, so
// it stays put; a duplicate keeps its full id.
export function keyOf(item) {
  const id = String(item?.id ?? "");
  const m = /^(.*)\|(\d+)$/.exec(id);
  if (!m) return id;
  return m[2] === "0" ? m[1] : id;
}

// An item's names for its routes (route(names, "menuBarIcon")): its key,
// its full id and its bundle id.
export function routeNames(item) {
  return [...new Set([keyOf(item), String(item?.id ?? ""), String(item?.bundle ?? "")].filter(Boolean))];
}

// Whether `entry` (from `keep`) names `item`: its key, its full id, or a
// bare bundle id for the first item of that bundle.
export function names(entry, item) {
  if (typeof entry !== "string" || !entry) return false;
  if (entry === keyOf(item) || entry === item?.id) return true;
  return !entry.includes("|") && entry === item?.bundle && /\|0$/.test(String(item?.id ?? ""));
}

// The items kept in the band (in `keep`'s order) and the rest (in the menu
// bar's order).
export function split(items, keep) {
  const list = Array.isArray(items) ? items : [];
  const wanted = Array.isArray(keep) ? keep : [];
  const kept = [];
  for (const entry of wanted) {
    const found = list.find((i) => names(entry, i) && !kept.includes(i));
    if (found) kept.push(found);
  }
  return { kept, rest: list.filter((i) => !kept.includes(i)) };
}

// `keep` with `item` kept (at the end) or moved to More.
export function setKept(keep, item, on) {
  const list = (Array.isArray(keep) ? keep : []).filter((e) => !names(e, item));
  return on ? [...list, keyOf(item)] : list;
}

// How long an item that stopped showing is still listed: macOS 27.2 drops
// folded items while the menu bar is collapsed.
export const HOLD = 60_000;

// The list to show: what was just read, plus items from `prev` (each with
// `seen`, when last read) missing from it for less than `hold`, or for good
// while `stay(item)` (Managr hid it in the menu bar), each after the item
// it followed. Returns items with `seen`.
// Managr's own menu bar item: it's Managr, so the band never shows it.
export const notManagr = (items) => (items ?? []).filter((i) => !String(i?.bundle ?? "").startsWith("dev.irrg.managr"));

// An item the newer read replaced (its bundle came back under an id not
// listed before: an identifier that changed) is dropped, and at most
// MAX_HELD missing items are held, the most recently seen.
export const MAX_HELD = 24;
export function remember(prev, list, now, hold = HOLD, stay = () => false) {
  const out = (list ?? []).map((i) => ({ ...i, seen: now }));
  const ids = new Set(out.map((i) => i.id));
  const before = new Set((prev ?? []).map((i) => i.id));
  // Bundles that came back with an id not listed before.
  const renewed = new Set(out.filter((i) => i.bundle && !before.has(i.id)).map((i) => i.bundle));
  // What Managr hid first (Apple's, as last seen, have no read time), then the most recently seen.
  const held = (prev ?? [])
    .filter((old) => !ids.has(old.id) && !(old.bundle && renewed.has(old.bundle)) && (now - (old.seen ?? 0) < hold || stay(old)))
    .sort((a, b) => Number(stay(b)) - Number(stay(a)) || (b.seen ?? 0) - (a.seen ?? 0))
    .slice(0, MAX_HELD);
  const keep = new Set(held);
  let after = -1;
  for (const old of prev ?? []) {
    const at = out.findIndex((i) => i.id === old.id);
    if (at >= 0) {
      after = at;
      continue;
    }
    if (!keep.has(old) || ids.has(old.id)) continue;
    out.splice(after + 1, 0, old);
    ids.add(old.id);
    after += 1;
  }
  return out;
}

// Polling: not while a read is running, nor sooner than `every` after the
// last one started.
export const EVERY = 2000;
export function due(last, now, busy, every = EVERY) {
  return !busy && now - (last ?? 0) >= every;
}

// The band's length along the rail and its size across it: `cells` icons
// `glyph` square, `gap` apart, in two lines across when wrapped. `cells` is
// a count, or each cell's length along as a share of `glyph` (More is 0.5);
// a wrapped line is as long as its longer cell.
export function bandSize(cells, glyph, gap, wrap = false) {
  const sizes = typeof cells === "number" ? Array(cells).fill(1) : cells;
  const lines = [];
  for (let i = 0; i < sizes.length; i += wrap ? 2 : 1) lines.push(wrap ? Math.max(...sizes.slice(i, i + 2)) : sizes[i]);
  const along = lines.reduce((sum, l) => sum + l * glyph, 0);
  return {
    length: Math.max(0, along + Math.max(0, lines.length - 1) * gap),
    across: wrap && sizes.length > 1 ? 2 * glyph + gap : glyph,
  };
}

// The rail's popFrame and the spaces mod's tagFrame, copied (mods can't
// import each other); test/pop-frame.test.js checks they match.
export const POP_WIDTH = 300;
export function popFrame(anchor, side = "left") {
  const middle = Math.round(anchor.y + anchor.height / 2 - 30);
  if (side === "right") return { frame: { x: anchor.x - 10 - POP_WIDTH, y: middle, width: POP_WIDTH, height: 60 }, fit: "center" };
  if (side === "bottom") return { frame: { x: anchor.x - 8, y: anchor.y - 10 - 60, width: POP_WIDTH, height: 60 }, fit: "end" };
  return { frame: { x: anchor.x + anchor.width + 10, y: middle, width: POP_WIDTH, height: 60 }, fit: "center" };
}

export const TAG_WIDTH = 240;
export function tagFrame(anchor, side = "left") {
  const h = 28;
  const y = anchor.y + Math.round((anchor.height - h) / 2);
  if (side === "right") return { x: anchor.x - 10 - TAG_WIDTH, y, width: TAG_WIDTH, height: h };
  if (side === "bottom") return { x: anchor.x - 8, y: anchor.y - 10 - h, width: TAG_WIDTH, height: h };
  return { x: anchor.x + anchor.width + 10, y, width: TAG_WIDTH, height: h };
}

// Whether `item` is kept, by id: the list is read afresh each refresh, so
// the same item comes back as a new object.
export function isKept(items, keep, item) {
  return split(items, keep).kept.some((i) => i.id === item?.id);
}

// Apple's items as last seen, to keep showing while Managr hides them in
// the menu bar (they're gone from Accessibility then). Only what's needed.
export function ghosts(items) {
  return (items ?? [])
    .filter((i) => String(i?.bundle ?? "").startsWith("com.apple.menuextra."))
    .map(({ id, app, bundle, title }) => ({ id, app, bundle, title, frame: { x: 0, y: 0, width: 0, height: 0 }, seen: 0 }));
}

// The note for a hiding error that wants the menu bar's file allowed in
// Preferences › Permissions.
export const needsFile = (error) => Boolean(error) && /Preferences › Permissions/.test(error);
