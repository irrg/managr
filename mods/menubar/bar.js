// Pure geometry for the Menu Bar mod's bar: a bar of its own on the main
// screen's menu bar, over the items macOS draws there, from the leftmost
// of them to the clock's right end (at least as wide as what it holds),
// never over the front app's menus. Tested in Node
// (test/menubar-bar.test.js).

// How far in from the screen's edge cards stay; the room inside each end
// of the bar (its rounded ends need it).
export const BAR_MARGIN = 8;
export const BAR_PAD = 6;
// The room kept clear at the screen's right end when no drawn item is
// known: where macOS shows its privacy indicator (the camera, microphone or
// screen dot) over the menu bar. Its window isn't listed while nothing
// records, so a fixed reserve. With items known the bar ends just past the
// rightmost (the clock), which leaves that corner clear anyway.
export const CORNER = 24;
// The bar's edge, inside its width.
export const BAR_EDGE = 1;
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

// Sizes on a menu bar `height` tall: the bar's height (`pill`, 24 in
// a 33 pt menu bar, 4 pt short of a lower one), the glyph (16 pt, as
// macOS draws its items; less in a very low bar), a cell's width (10 pt
// between glyphs, as between macOS's items), More's (narrower) and the
// divider after it.
export function barMetrics(height) {
  const pill = Math.max(16, Math.min(24, height - 4));
  const glyph = Math.min(16, pill - 4);
  const cell = glyph + 10;
  return { height, pill, glyph, cell, more: glyph + 6, divider: 9 };
}

// The width of what the bar holds: its cells `widths` wide, the room
// inside each end and its edge.
export function barWidth(widths) {
  return 2 * (BAR_PAD + BAR_EDGE) + (widths ?? []).reduce((sum, w) => sum + w, 0);
}

// The left edge of the leftmost item macOS draws in the menu bar of
// `screen` (`items` from menuBarItems(); switched-off ones have no frame),
// or null when none shows there.
function drawn(items, screen, height) {
  const f = screen.frame;
  return (items ?? [])
    .filter((i) => !i?.hidden && i?.frame && i.frame.width > 0 && i.frame.height > 0)
    .filter(({ frame: r }) => r.x >= f.x - 1 && r.x + r.width <= f.x + f.width + 1 && r.y >= f.y - 2 && r.y < f.y + height);
}

export function itemsLeft(items, screen, height) {
  const xs = drawn(items, screen, height).map((i) => i.frame.x);
  return xs.length ? Math.min(...xs) : null;
}

// The right end of the rightmost item drawn (the clock): the bar covers up
// to it, and the privacy indicator shows right of it.
export function itemsRight(items, screen, height) {
  const xs = drawn(items, screen, height).map((i) => i.frame.x + i.frame.width);
  return xs.length ? Math.max(...xs) : null;
}

// The bar's frame on the menu bar of `screen` (the main one), `height`
// tall: `pill` tall centred in it, its right end 2 pt past the rightmost
// item drawn there (the clock), at least 4 pt short of the screen's edge
// (CORNER short when no item is known), reaching left over the
// items drawn there (`items`, and `drawn`, from menuBarDrawn(): what
// menuBarItems() doesn't list, Managr's own item among them, is drawn
// too) and at least `content` wide; never over the
// front app's menus (`menus`, from appMenus(), or null): it stops short of
// them, and `short` says so.
export function barOnMenuBar({ screen, height, pill = height, items, drawn: span, menus, content }) {
  const f = screen.frame;
  const all = span && span.width > 0 ? [...(items ?? []), { frame: { x: span.x, y: f.y, width: span.width, height } }] : items;
  // To the clock's right end (so nothing peeks out), never into the
  // corner the privacy indicator uses.
  const last = itemsRight(all, screen, height);
  const right = Math.min(f.x + f.width - 4, last != null ? Math.ceil(last) + 2 : f.x + f.width - CORNER);
  const under = itemsLeft(all, screen, height);
  const want = Math.round(Math.min(under ?? right, right - content));
  const floor = menus && menus.width > 0 ? Math.ceil(menus.x + menus.width + MENUS_GAP) : f.x;
  const x = Math.max(want, floor);
  const y = f.y + Math.round((height - pill) / 2);
  return { frame: { x, y, width: right - x, height: pill }, short: want < floor };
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
