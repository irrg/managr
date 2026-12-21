// Pure geometry for the Menu Bar mod's bar: a bar of its own on the main
// screen's menu bar, over the items macOS draws there, from the leftmost
// of them to the screen's right edge (at least as wide as what it holds),
// never over the front app's menus. Tested in Node
// (test/menubar-bar.test.js).

// How far in from the screen's edge cards stay; the room inside each end
// of the bar.
export const BAR_MARGIN = 8;
export const BAR_PAD = 4;
// The room kept clear right of the front app's menus.
export const MENUS_GAP = 8;
// The bar's height when the menu bar's isn't known.
export const MENU_BAR = 24;

// Which place the Menu Bar mod's items show in (the `place` setting):
// "bar" unless it's "rail".
export const placeOf = (s) => (s?.place === "rail" ? "rail" : "bar");

// The menu bar's height on `screen` (from screens()): the gap between the
// whole screen's top and its usable area's. MENU_BAR when there's none,
// or something odd.
export function menuBarHeight(screen) {
  const gap = screen?.frame && screen?.visible ? screen.visible.y - screen.frame.y : 0;
  return gap >= 20 && gap <= 60 ? Math.round(gap) : MENU_BAR;
}

// The bar's height on `screen`: the menu bar's own (`bar`, from
// menuBar()) when it's sensible, else the screen's gap for it.
export function barHeight(screen, bar) {
  const h = bar?.frame?.height;
  return h >= 20 && h <= 60 ? Math.round(h) : menuBarHeight(screen);
}

// Sizes in a bar `height` tall: the glyph (16 in a 24 pt bar, at most 18),
// a cell's width, and More's (shorter).
export function barMetrics(height) {
  const glyph = Math.max(14, Math.min(18, Math.round(height * 0.66)));
  const cell = glyph + 12;
  return { height, glyph, cell, more: Math.round(cell * 0.6) };
}

// The width of what the bar holds: its cells `widths` wide and the room
// inside each end.
export function barWidth(widths) {
  return 2 * BAR_PAD + (widths ?? []).reduce((sum, w) => sum + w, 0);
}

// The left edge of the leftmost item macOS draws in the menu bar of
// `screen` (`items` from menuBarItems(); switched-off ones have no frame),
// or null when none shows there.
export function itemsLeft(items, screen, height) {
  const f = screen.frame;
  const xs = (items ?? [])
    .filter((i) => !i?.hidden && i?.frame && i.frame.width > 0 && i.frame.height > 0)
    .filter(({ frame: r }) => r.x >= f.x - 1 && r.x + r.width <= f.x + f.width + 1 && r.y >= f.y - 2 && r.y < f.y + height)
    .map((i) => i.frame.x);
  return xs.length ? Math.min(...xs) : null;
}

// The bar's frame on the menu bar of `screen` (the main one): `height`
// tall at the screen's top, its right end at the screen's, reaching left
// over the items drawn there (`items`) and at least `content` wide; never
// over the front app's menus (`menus`, from appMenus(), or null): it stops
// short of them, and `short` says so.
export function barOnMenuBar({ screen, height, items, menus, content }) {
  const f = screen.frame;
  const right = f.x + f.width;
  const under = itemsLeft(items, screen, height);
  const want = Math.round(Math.min(under ?? right, right - content));
  const floor = menus && menus.width > 0 ? Math.ceil(menus.x + menus.width + MENUS_GAP) : f.x;
  const x = Math.max(want, floor);
  return { frame: { x, y: f.y, width: right - x, height }, short: want < floor };
}

// A card under a bar icon at `anchor` (screen points): centered on it,
// on the screen, 6 pt under the bar; it grows down ("start").
export const POP_WIDTH = 300;
export function cardBelow(anchor, visible, margin = BAR_MARGIN) {
  const right = visible.x + visible.width - margin;
  const x = Math.max(visible.x + margin, Math.min(Math.round(anchor.x + anchor.width / 2 - POP_WIDTH / 2), right - POP_WIDTH));
  return { frame: { x, y: anchor.y + anchor.height + 6, width: POP_WIDTH, height: 60 }, fit: "start" };
}

// A hover tag under a bar icon: its right end at the icon's (the tag
// draws right-aligned), 6 pt under the bar.
export const TAG_WIDTH = 240;
export function tagBelow(anchor) {
  return { x: Math.round(anchor.x + anchor.width - TAG_WIDTH), y: anchor.y + anchor.height + 6, width: TAG_WIDTH, height: 28 };
}

// The way from a bar icon to its card: straight down from it, as wide as
// the icon. Other surfaces let the pointer pass along it.
export function pathDown(anchor, far = 100000) {
  return { x: anchor.x, y: anchor.y, width: anchor.width, height: far };
}

// Whether `p` is inside `r`.
export const inside = (p, r) => Boolean(r) && p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height;
