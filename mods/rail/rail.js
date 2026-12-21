// Pure logic for the rail, testable in Node.

export const SIDES = ["left", "right", "bottom"];

// Sizes: the icon size in 4 pt steps, the
// rail's thickness from it (the icon and room for the running dot), and the
// shortest it can be along its edge.
export const MIN_ICON = 32;
export const MAX_ICON = 64;
export const STANDARD_ICON = 40;
export const MIN_LENGTH = 160;

// `icon_size` as used: a whole step within range, else standard.
export function snapIcon(v) {
  if (typeof v !== "number" || !Number.isFinite(v)) return STANDARD_ICON;
  return Math.max(MIN_ICON, Math.min(MAX_ICON, Math.round(v / 4) * 4));
}

// The rail's thickness (its width, or its height on the bottom): 62 at the
// standard icon size.
export const thickness = (icon) => Math.round(icon * 1.55);

// The rail's frame in a screen's visible area, from its settings: on edge
// `side`, `margin` from the screen's edges, `length` along it (null fills
// it) at `position` ("start" is the top, or the left on the bottom).
export function railFrame(visible, { side = "left", icon = STANDARD_ICON, length = null, position = "center", margin = 5, wide = false, trim = 0 } = {}) {
  const thick = wide && side !== "bottom" ? EXPANDED : thickness(icon);
  const m = Math.max(0, typeof margin === "number" ? margin : 5);
  const bottom = side === "bottom";
  const avail = Math.max(0, (bottom ? visible.width : visible.height) - 2 * m);
  // Wide on a side, it takes the whole edge: the length, position and trim
  // don't apply (wideSizes shares out the room).
  const full = wide && !bottom;
  const set = !full && typeof length === "number" ? Math.max(Math.min(MIN_LENGTH, avail), Math.min(length, avail)) : avail;
  // Shortened so this space's apps end on a whole icon (wholeIconsTrim).
  const len = full ? avail : Math.max(Math.min(MIN_LENGTH, set), set - (trim > 0 ? trim : 0));
  const along = m + Math.round(full || position === "start" ? 0 : position === "end" ? avail - len : (avail - len) / 2);
  if (bottom) return { x: visible.x + along, y: visible.y + visible.height - thick - m, width: len, height: thick };
  if (side === "right") return { x: visible.x + visible.width - thick - m, y: visible.y + along, width: thick, height: len };
  return { x: visible.x + m, y: visible.y + along, width: thick, height: len };
}

// How much to shorten the rail so this space's apps, `room` long without
// any trim, hold a whole number of icons (`pitch` apart, `gap` between
// them), however many apps the space has: the rail is the same length on
// every space, and apps that overflow end on a whole icon. As the Rust
// Rail's.
export function wholeIconsTrim(room, pitch, gap) {
  // Whole points first: a measured length ending in .5 left exactly half a
  // point over, trimmed a whole icon, and never settled.
  const over = (((Math.round(room) + gap) % pitch) + pitch) % pitch;
  return over < 0.5 || pitch - over < 0.5 ? 0 : Math.round(over);
}

// How far the inner edge is dragged past the largest size (or back in)
// before the rail switches between narrow and wide.
export const RESIZE_STEP = 40;

// The inner edge (the one facing the screen's middle) dragged `outward`
// (toward the middle; negative is back) from icon size `start`: the
// size whose rail reaches that far, a step at a
// time; narrow on a side (`canWiden`), wide once dragged RESIZE_STEP past
// the largest size; wide, narrow again once dragged RESIZE_STEP back in.
// { size } | { wide: true | false } | null (nothing changes).
export function resized(start, outward, wide, canWiden) {
  if (wide) return outward < -RESIZE_STEP ? { wide: false } : null;
  const reach = thickness(start) + outward;
  if (canWiden && reach > thickness(MAX_ICON) + RESIZE_STEP) return { wide: true };
  return { size: snapIcon((reach / thickness(STANDARD_ICON)) * STANDARD_ICON) };
}

// Toward the screen's middle from the rail's edge, from `from` to `p`.
export function outwardBy(from, p, side = "left") {
  return side === "right" ? from.x - p.x : side === "bottom" ? from.y - p.y : p.x - from.x;
}

// The rail's length with one end dragged to `a` (along the rail, in the
// same points as `start`), the rail running from `start` for `len`, `avail`
// long at most, in whole icons (`pitch` a step) from the length it has. A
// rail at its start only grows from its end, at its end only from its
// start, centered from both. undefined: that end doesn't move it; null: it
// fills the edge.
export function draggedLength(position, end, a, start, len, avail, pitch) {
  const middle = start + len / 2;
  let want;
  if (position === "start" && end) want = a - start;
  else if (position === "end" && !end) want = start + len - a;
  else if (position !== "start" && position !== "end") want = end ? 2 * (a - middle) : 2 * (middle - a);
  else return undefined;
  if (want >= avail - 2) return null;
  const snapped = len + Math.round((want - len) / pitch) * pitch;
  return Math.round(Math.max(MIN_LENGTH, snapped));
}

// A section's size with its line dragged from `from` to `a` (along the
// rail), the section `start` long then: the pinned apps (`pinned`) grow as
// their line moves on, the spaces as theirs moves back. Whole icons only
// (`pitch` apart, `gap` between: n of them take n × pitch − gap), at least
// one; all of them (`natural`) or more is null: it fits.
export function sectionSize(pinned, from, start, a, pitch, natural, gap = 0) {
  const want = pinned ? start + (a - from) : start - (a - from);
  if (want >= natural - 1) return null;
  const rows = Math.max(1, Math.round((want + gap) / pitch));
  const size = rows * pitch - gap;
  return size >= natural - gap - 1 ? null : size;
}

// Rows this space's apps keep on the wide rail before the pinned apps give
// up room for them.
export const MIN_APP_ROWS = 3;

// The pinned apps' size on the wide rail: all of them (null) when they and
// MIN_APP_ROWS of this space's apps fit in `shared` (the room the two share,
// as measured: the rail less the spaces, the items and the lines); else
// `pinned_size` (`set`), or as many whole rows as leave this space's apps
// theirs, at least one. `natural` is all the pinned apps' length, `pitch`
// and `gap` as in sectionSize. Not measured yet (`shared` 0): null.
export function widePinned(natural, set, shared, pitch, gap = 0) {
  const keep = MIN_APP_ROWS * pitch - gap;
  if (!(shared > 0) || natural + keep <= shared) return null;
  // Whole rows (n take n × pitch − gap) in what this space's apps leave.
  const rows = Math.max(1, Math.floor((shared - keep + gap) / pitch));
  const cap = rows * pitch - gap;
  const size = typeof set === "number" && set > 0 ? Math.min(set, cap) : cap;
  return size >= natural ? null : size;
}

// A theme color ("#rrggbb" or "#rrggbbaa") at another opacity.
export function withAlpha(hex, alpha) {
  const a = Math.round(Math.max(0, Math.min(1, alpha)) * 255).toString(16).padStart(2, "0");
  return hex.slice(0, 7) + a;
}

// What the rail holds, top down (left to
// right on the bottom): pinned apps (and apps shown on all spaces), this
// space's apps, the spaces, with lines between. Each is a mod with a stable
// key and the props it gets (where the window is, and the rail in it; its thickness, the icon
// size, the edge, wide), and scrolls on its own: `size` is its length along
// the rail (`pinned_size`; null fits it), and this space's
// apps take what's left (`grow`).
// The size spaces and the items at the end are drawn at: the icon size,
// but no bigger than the standard (a bigger rail grows its apps, not
// their glyphs' squares). Wide, the icon size.
export function glyphSize(icon, wide = false) {
  return wide ? icon : Math.min(icon, STANDARD_ICON);
}

// How the small icons (the spaces, the items at the end) are laid out:
// "row" along the rail as before; "wrap" folds each set onto two lines
// across the rail; "storeys" puts the spaces and the items side by side
// across it, one set per line.
export const SMALL_ICONS = ["row", "wrap", "storeys"];

// Room left over when two small icons sit across the rail: the gap
// between them and a thin line between storeys.
export const ACROSS_ROOM = 6;

// Whether two small icons fit across the rail's thickness (never wide).
export function twoFit(icon, wide = false, side = "left") {
  if (wide && side !== "bottom") return false;
  return 2 * glyphSize(icon) + ACROSS_ROOM <= thickness(icon);
}

// The layout in use for `small_icons`: "row" when two don't fit, and
// when storeys would have only the spaces (no items).
export function smallLayout(setting, icon, wide = false, side = "left", items = 1) {
  const mode = SMALL_ICONS.includes(setting) ? setting : "row";
  if (mode === "row" || !twoFit(icon, wide, side)) return "row";
  return mode === "storeys" && items === 0 ? "row" : mode;
}

// A list in twos: the lines across the rail when wrapped (columns on the
// bottom, rows on a side), in order.
export function inPairs(list) {
  const out = [];
  for (let i = 0; i < list.length; i += 2) out.push(list.slice(i, i + 2));
  return out;
}

export function sections(frame, icon, side = "left", wide = false, sizes = {}, rail = frame, small = "row") {
  const props = { frame, rail, width: wide && side !== "bottom" ? EXPANDED : thickness(icon), icon, side, wide };
  const size = (v) => (typeof v === "number" && v > 0 ? v : null);
  return [
    { mod: "apps", key: "pinned", props: { ...props, holds: "pinned" }, size: size(sizes.pinned) },
    { line: true, key: "line-pinned" },
    { mod: "apps", key: "space", props: { ...props, holds: "space" }, grow: true },
    { line: true, key: "line-spaces" },
    // The spaces always show whole (their swipe switches spaces, so they
    // can't scroll): no size, no scroll box.
    { mod: "spaces", key: "spaces", props: { ...props, icon: glyphSize(icon, wide), small }, clips: true },
  ];
}

// The `items` setting (mods' names, for the rail's end) as mods drawn in
// the rail's place, an icon's size. Anything but a name is dropped.
// Items get what the spec promises rail mods (size "icon" and the app
// icon's shape, as the apps mod's routedProps gives), plus the rail's
// frame and side.
export function endItems(items, frame, icon, side = "left", small = "row", wide = false) {
  return (Array.isArray(items) ? items : [])
    .filter((name) => typeof name === "string" && name)
    .map((name) => ({
      mod: name,
      key: `item-${name}`,
      // An icon's box, and the icon's shape inside it.
      props: {
        place: "rail",
        size: "icon",
        width: icon,
        height: icon,
        icon: { size: icon * 0.8, radius: icon * 0.175, inset: icon * 0.1 },
        frame,
        side,
        // The small icons' layout, for an item drawing a band of them.
        small,
        // Wide: a band may use the rail's width for names (`room` points).
        wide: Boolean(wide) && side !== "bottom",
        room: wide && side !== "bottom" ? EXPANDED - 2 * Math.round((thickness(STANDARD_ICON) - STANDARD_ICON) / 2) : null,
      },
    }));
}

// On a left rail, how far right of center its icons (and their dots)
// sit, in points: Robb's eye, against the screen's edge.
export const LEFT_NUDGE = 2;

// Space between icons, as in the Dock: 2 at the standard size.
export const gap = (icon) => Math.round(icon / 20);

// The wide rail (names beside icons, on a side): as wide as four spaces in
// a row, with the narrow rail's room on either side; its icons always the
// standard size.
export const WIDE_SPACES = 4;
export const EXPANDED =
  WIDE_SPACES * (STANDARD_ICON + gap(STANDARD_ICON)) - gap(STANDARD_ICON) + 2 * Math.round((thickness(STANDARD_ICON) - STANDARD_ICON) / 2);

// Where the rail sits while auto-hidden: slid out past its edge by its
// thickness and margin, so none of it shows.
export function hiddenFrame(frame, visible, side = "left") {
  // Past the edge by its shadow's room too, so no shadow shows.
  if (side === "bottom") return { ...frame, y: visible.y + visible.height + 1 + SHADOW_ROOM };
  if (side === "right") return { ...frame, x: visible.x + visible.width + 1 + SHADOW_ROOM };
  return { ...frame, x: visible.x - frame.width - 1 - SHADOW_ROOM };
}

// Clear room around the rail in its window, for its shadow (the Rust
// Rail's 24 pt); clicks pass through it. Toward the screen's edge there's
// only the margin, so the window stays off a screen beside it.
export const SHADOW_ROOM = 24;

export function roomFor(side = "left", margin = 5) {
  const m = Math.max(0, typeof margin === "number" ? margin : 5);
  const r = SHADOW_ROOM;
  const room = { top: r, right: r, bottom: r, left: r };
  room[side === "bottom" ? "bottom" : side === "right" ? "right" : "left"] = Math.min(r, m);
  return room;
}

// The window holding rail `frame` with `room` around it.
export function padded(frame, room) {
  return { x: frame.x - room.left, y: frame.y - room.top, width: frame.width + room.left + room.right, height: frame.height + room.top + room.bottom };
}

// How close to the screen's edge the pointer brings an auto-hidden rail
// back, in points.
export const EDGE = 3;

// Whether pointer `p` touches the screen's edge the rail is on, along the
// rail (its shown `frame`): what brings an auto-hidden rail back.
export function touchesEdge(p, frame, visible, side = "left") {
  if (side === "bottom") return p.y >= visible.y + visible.height - EDGE && p.x >= frame.x && p.x <= frame.x + frame.width;
  const along = p.y >= frame.y && p.y <= frame.y + frame.height;
  if (side === "right") return along && p.x >= visible.x + visible.width - EDGE;
  return along && p.x <= visible.x + EDGE;
}

// The rail partway through its slide: `reveal` 0 is hidden, 1 shown.
export function slideFrame(hidden, shown, reveal) {
  const r = Math.max(0, Math.min(1, reveal));
  const mix = (a, b) => Math.round(a + (b - a) * r);
  return { x: mix(hidden.x, shown.x), y: mix(hidden.y, shown.y), width: shown.width, height: shown.height };
}

// One step of the slide toward `target` (0 or 1): a quarter of the whole
// way each check (four checks, about 130 ms), landing
// exactly.
export const SLIDE_STEP = 0.25;
export function slideStep(reveal, target) {
  return target > reveal ? Math.min(target, reveal + SLIDE_STEP) : Math.max(target, reveal - SLIDE_STEP);
}

// Whether `p` is inside `r`.
export const inside = (p, r) => p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height;

// Rift's room for the rail ({ left, right, bottom }): its thickness and the
// margin either side, on its edge; none when it's switched off or hides
// itself (windows get the whole screen).
export function gapsFor(frame, side = "left", margin = 5, away = false) {
  const none = { left: 0, right: 0, bottom: 0 };
  if (away || !frame) return none;
  const m = Math.max(0, typeof margin === "number" ? margin : 5);
  if (side === "bottom") return { ...none, bottom: frame.height + 2 * m };
  return { ...none, [side === "right" ? "right" : "left"]: frame.width + 2 * m };
}

// Where a popover opens beside an anchor (in screen points), toward the
// screen's middle, and which end stays put as it fits. Mods can't import
// each other, so mods/apps/apps.js has a copy: the two must match
// (test/pop-frame.test.js checks).
export const POP_WIDTH = 300;
export function popFrame(anchor, side = "left") {
  // Beside a side rail, centered on the row; the window keeps that middle
  // as it fits its content, moving to stay on the screen ("center").
  const middle = Math.round(anchor.y + anchor.height / 2 - 30);
  if (side === "right") return { frame: { x: anchor.x - 10 - POP_WIDTH, y: middle, width: POP_WIDTH, height: 60 }, fit: "center" };
  if (side === "bottom") return { frame: { x: anchor.x - 8, y: anchor.y - 10 - 60, width: POP_WIDTH, height: 60 }, fit: "end" };
  return { frame: { x: anchor.x + anchor.width + 10, y: middle, width: POP_WIDTH, height: 60 }, fit: "center" };
}

// The rail's `items` as drawn: mods' names, with the Menu Bar mod's band
// only while its `place` is "rail" (as a bar of its own it isn't in the
// rail; your list stays as it is).
export function railItems(items, menubarPlace = "bar") {
  const list = (Array.isArray(items) ? items : ["trash", "preferences"]).filter((n) => typeof n === "string" && n);
  return menubarPlace === "rail" ? list : list.filter((n) => n !== "menubar");
}

// Where lines go among the items at the rail's end: before each entry
// (by index) that follows a band, or that is a band after another entry.
// `bands` says which entries are bands.
export function bandLines(bands) {
  const out = [];
  for (let i = 1; i < bands.length; i++) if (bands[i] || bands[i - 1]) out.push(i);
  return out;
}

// The rail's frame for others to keep clear of (the Menu Bar mod's bar):
// only while it shows for good (not switched off or hiding itself).
export function keepout(frame, hidden = false, autohide = false) {
  return hidden || autohide || !frame ? null : frame;
}
