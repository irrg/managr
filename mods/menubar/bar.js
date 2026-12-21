// Pure geometry for the Menu Bar mod's bar: a small bar of its own at the
// main screen's top right, under the menu bar, as tall as the menu bar and
// as wide as what it holds, growing left. Tested in Node
// (test/menubar-bar.test.js).

// Where the bar sits: this far in from the screen's right edge and under
// the menu bar; this much room inside each end.
export const BAR_MARGIN = 8;
export const BAR_GAP = 4;
export const BAR_PAD = 4;
// Clear room around the bar in its window, for its shadow (as the rail's);
// clicks pass through it.
export const BAR_ROOM = 24;
// The bar's height when the menu bar takes no room (it hides itself).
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

// Sizes in a bar `height` tall: the glyph (16 in a 24 pt bar, at most 18),
// a cell's width, and More's (shorter).
export function barMetrics(height) {
  const glyph = Math.max(14, Math.min(18, Math.round(height * 0.66)));
  const cell = glyph + 12;
  return { height, glyph, cell, more: Math.round(cell * 0.6) };
}

// The bar's width for cells `widths` wide: theirs, the room inside each
// end, and its 1 pt edge each side.
export function barWidth(widths) {
  return 2 * (BAR_PAD + 1) + (widths ?? []).reduce((sum, w) => sum + w, 0);
}

// The bar's frame in the main screen's usable area `visible`: its right
// edge `margin` in from the screen's, its top just under the menu bar.
// `keepout` is a frame to keep clear of (the rail, shown for good on the
// right): a bar it would overlap moves left of it.
export function barFrame(visible, width, height, keepout = null, margin = BAR_MARGIN) {
  let right = visible.x + visible.width - margin;
  const y = visible.y + BAR_GAP;
  const k = keepout;
  if (k && k.y < y + height && k.y + k.height > y && k.x < right && k.x + k.width > right - width) right = k.x - margin;
  return { x: Math.round(right - width), y, width, height };
}

// Room around the bar in its window: up to the menu bar above, the margin
// toward the screen's edge, the shadow's room elsewhere.
export function barRoom(margin = BAR_MARGIN) {
  return { top: BAR_GAP, right: Math.min(BAR_ROOM, margin), bottom: BAR_ROOM, left: BAR_ROOM };
}

// The window holding `frame` with `room` around it.
export function padded(frame, room) {
  return { x: frame.x - room.left, y: frame.y - room.top, width: frame.width + room.left + room.right, height: frame.height + room.top + room.bottom };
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
