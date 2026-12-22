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
export function railFrame(visible, { side = "left", icon = STANDARD_ICON, length = null, position = "center", margin = 5, trim = 0 } = {}) {
  const thick = thickness(icon);
  const m = Math.max(0, typeof margin === "number" ? margin : 5);
  const bottom = side === "bottom";
  const avail = Math.max(0, (bottom ? visible.width : visible.height) - 2 * m);
  const set = typeof length === "number" ? Math.max(Math.min(MIN_LENGTH, avail), Math.min(length, avail)) : avail;
  // Shortened so this space's apps end on a whole icon (wholeIconsTrim).
  const len = Math.max(Math.min(MIN_LENGTH, set), set - (trim > 0 ? trim : 0));
  const along = m + Math.round(position === "start" ? 0 : position === "end" ? avail - len : (avail - len) / 2);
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

// The inner edge (the one facing the screen's middle) dragged `outward`
// (toward the middle; negative is back) from icon size `start`: the icon
// size whose rail reaches that far, a step at a time, within range.
export function resized(start, outward) {
  const reach = thickness(start) + outward;
  return snapIcon((reach / thickness(STANDARD_ICON)) * STANDARD_ICON);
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
// rail), the section `start` long then: a section before its line
// (`before`) grows as the line moves on, one after it as it moves back.
// Whole icons only
// (`pitch` apart, `gap` between: n of them take n × pitch − gap), at least
// one; all of them (`natural`) or more is null: it fits.
export function sectionSize(before, from, start, a, pitch, natural, gap = 0) {
  const want = before ? start + (a - from) : start - (a - from);
  if (want >= natural - 1) return null;
  const rows = Math.max(1, Math.round((want + gap) / pitch));
  const size = rows * pitch - gap;
  return size >= natural - gap - 1 ? null : size;
}

// A theme color ("#rrggbb" or "#rrggbbaa") at another opacity.
export function withAlpha(hex, alpha) {
  const a = Math.round(Math.max(0, Math.min(1, alpha)) * 255).toString(16).padStart(2, "0");
  return hex.slice(0, 7) + a;
}

// The size spaces and the items at the end are drawn at: the icon size,
// but no bigger than the standard (a bigger rail grows its apps, not
// their glyphs' squares).
export function glyphSize(icon) {
  return Math.min(icon, STANDARD_ICON);
}

// How the small icons (the items, a spaces provider's spaces) are laid
// out: "row" along the rail; "wrap" folds each set onto two lines across
// the rail. Anything else (the old "storeys" among them) is a row.
export const SMALL_ICONS = ["row", "wrap"];

// Room left over when two small icons sit across the rail: the gap
// between them.
export const ACROSS_ROOM = 6;

// Whether two small icons fit across the rail's thickness.
export function twoFit(icon) {
  return 2 * glyphSize(icon) + ACROSS_ROOM <= thickness(icon);
}

// The layout in use for `small_icons`: "wrap" when set and two fit
// across, else "row".
export function smallLayout(setting, icon) {
  return setting === "wrap" && twoFit(icon) ? "wrap" : "row";
}

// A list in twos: the lines across the rail when wrapped (columns on the
// bottom, rows on a side), in order.
export function inPairs(list) {
  const out = [];
  for (let i = 0; i < list.length; i += 2) out.push(list.slice(i, i + 2));
  return out;
}

// Sections: the rail is the `sections` setting, in order, each a mod
// embedded in it (decision 0030). The forms an entry takes:
// - { apps: [bundle ids or patterns], running?, name?, size? }: the apps
//   mod with this kept list (exact ids shown running or not, patterns
//   their running apps); `running: true` also takes in every running app
//   with a window no section claims, after a line
// - { items: [mod names], name?, size? }: small item mods (Trash)
// - { mod, props?, name?, size? }: any mod, embedded with props; the
//   other two are short for it ({ mod: "apps", props: { apps, running } })
// Without `sections` (or with an empty list), the default from the
// settings before it: the pinned apps with the running ones, then
// `items` (and, while a spaces provider is on, its mod between).

// Whether `sections` is in use: a list with something in it. As
// mods/apps/apps.js decides (test/sections.test.js checks).
export const sectionsSet = (raw) => Array.isArray(raw) && raw.length > 0;

const strings = (v) => (Array.isArray(v) ? v.filter((x) => typeof x === "string" && x) : []);
const positive = (v) => (typeof v === "number" && Number.isFinite(v) && v > 0 ? v : null);

// One entry as the rail reads it: { kind: "apps", apps, running } |
// { kind: "items", items } | { kind: "mod", mod, props }, each with
// `name` and `size` (null unset); null for anything else.
export function readSection(entry) {
  if (!entry || typeof entry !== "object" || Array.isArray(entry)) return null;
  const name = typeof entry.name === "string" && entry.name.trim() ? entry.name.trim() : null;
  const size = positive(entry.size);
  if (typeof entry.mod === "string") {
    if (!entry.mod) return null;
    const props = entry.props && typeof entry.props === "object" && !Array.isArray(entry.props) ? entry.props : {};
    if (entry.mod === "apps") return { kind: "apps", apps: strings(props.apps), running: props.running === true || entry.running === true, name, size };
    return { kind: "mod", mod: entry.mod, props, name, size };
  }
  if ("apps" in entry || entry.running === true) return { kind: "apps", apps: strings(entry.apps), running: entry.running === true, name, size };
  if ("items" in entry) return { kind: "items", items: strings(entry.items), name, size };
  return null;
}

// The rail's sections from its settings: { sections, problems, source }.
// `raw` is `sections` as written; `pinned` (the windows mod's), `items`
// and `pinnedSize` build the default without it (`source` "pinned": the
// pinned apps' list and size stay where they were; else "sections").
// `provider` is the spaces provider's mod (null: none on), placed in the
// default only. `on` answers whether a mod is switched on (modEnabled):
// a switched-off mod's section goes, as do items that are off. Each
// section keeps `index` (its place in `raw`, null in the default but for
// the apps, 0) and, for apps, `claimed` (the patterns earlier sections
// keep: an app shows once, in the first that claims it) and `claimedAll`
// (every section's, which the running apps leave out). Only the first
// section with `running` takes them in; `problems` says so of the rest,
// and of entries left out.
export function resolveSections(raw, { pinned = [], items = ["trash", "preferences"], pinnedSize = null, provider = null, on = () => true } = {}) {
  const problems = [];
  let list;
  let source;
  if (sectionsSet(raw)) {
    source = "sections";
    list = [];
    raw.forEach((e, index) => {
      const s = readSection(e);
      if (s) list.push({ ...s, index, pos: index });
      else problems.push(`section ${index + 1} isn't { apps }, { items } or { mod }: left out`);
    });
  } else {
    if (raw != null && !Array.isArray(raw)) problems.push("sections isn't a list: the default rail shows");
    source = "pinned";
    // `pos`: each one's place in the default written out (defaultSections).
    list = [{ kind: "apps", index: 0, pos: 0, apps: strings(pinned), running: true, name: null, size: positive(pinnedSize) }];
    if (typeof provider === "string" && provider) list.push({ kind: "mod", index: null, pos: 1, mod: provider, props: {}, name: null, size: null });
    list.push({ kind: "items", index: null, pos: list.length, items: strings(items), name: null, size: null });
  }
  let running = false;
  for (const s of list) {
    if (s.kind !== "apps" || !s.running) continue;
    if (running) {
      s.running = false;
      problems.push(`section ${s.index + 1}: only the first section with "running": true takes in running apps; this one shows its own apps only`);
    }
    running = true;
  }
  const yes = (name) => on(name) !== false;
  const seenItems = new Set();
  list = list
    .map((s) => (s.kind === "items" ? { ...s, items: s.items.filter((n) => yes(n) && !seenItems.has(n) && seenItems.add(n)) } : s))
    .filter((s) => (s.kind === "mod" ? yes(s.mod) : s.kind === "items" ? s.items.length > 0 : true));
  const all = list.filter((s) => s.kind === "apps").flatMap((s) => s.apps);
  const before = [];
  for (const s of list) {
    if (s.kind !== "apps") continue;
    s.claimed = [...before];
    s.claimedAll = all;
    before.push(...s.apps);
  }
  return { sections: list, problems, source };
}

// A mod section's length along the rail: its `size` (points, as set), else
// the mod's own `length` (its mod.json's, in points at the standard icon
// size, scaled with the icon size in use: 1.2 times at 48), else null: it
// fits what the mod draws.
export function sectionLength(size, manifestLength, icon = STANDARD_ICON) {
  if (positive(size)) return size;
  const own = positive(manifestLength);
  return own ? Math.round((own * icon) / STANDARD_ICON) : null;
}

// What the rail draws for its sections, in order, top down (left to
// right on the bottom): lines between sections, and each section's parts, each with a stable key. An apps section is the
// apps mod with its kept list; the running one a second apps mod after a
// line inside it, taking what's left (`grow`). Items are small mods drawn
// as the rail's own (`items`). Any other mod gets its length (`length`,
// sectionLength) or fits (`clips`). Lines say which section they size
// when dragged (`sizes`): an apps section's kept apps, the line after
// them. `frame` is the window's (for menus), `rail` the rail's;
// `lengthOf(mod)` a mod's manifest length.
export function railParts(sections, frame, icon, side = "left", rail = frame, small = "row", lengthOf = () => null) {
  const base = { frame, rail, width: thickness(icon), icon, side };
  const glyph = glyphSize(icon);
  const out = [];
  sections.forEach((s, k) => {
    if (k > 0) {
      const prev = sections[k - 1];
      out.push({ line: true, key: `line-${k}`, pos: prev.pos, sizes: prev.kind === "apps" && !prev.running ? prev : null });
    }
    if (s.kind === "apps") {
      out.push({ mod: "apps", key: `s${k}-kept`, kept: true, pos: s.pos, section: s, size: s.size, props: { ...base, place: "section", holds: "kept", section: s.index, running: s.running, apps: s.apps, claimed: s.claimed ?? [] } });
      if (s.running) {
        out.push({ line: true, key: `line-${k}-running`, pos: s.pos, sizes: s });
        out.push({ mod: "apps", key: `s${k}-running`, grow: true, pos: s.pos, section: s, props: { ...base, place: "section", holds: "space", section: s.index, claimed: s.claimedAll ?? [] } });
      }
    } else if (s.kind === "items") {
      out.push({ items: endItems(s.items, frame, glyph, side), key: `s${k}-items`, pos: s.pos, size: s.size, section: s });
    } else {
      const length = sectionLength(s.size, lengthOf(s.mod), icon);
      out.push({ mod: s.mod, key: `s${k}-${s.mod}`, pos: s.pos, section: s, length, clips: length == null, props: { ...s.props, ...base, icon: glyph, place: "section", small, length } });
    }
  });
  return out;
}

// A section's `size` set (null clears it) in `sections` as written.
export function withSize(raw, index, size) {
  return raw.map((e, i) => {
    if (i !== index || !e || typeof e !== "object") return e;
    const { size: _old, ...rest } = e;
    return size == null ? rest : { ...rest, size };
  });
}

// Adding and removing sections from the rail (its right-click menu).
// Each edit writes `sections` as a whole. Without `sections` (unset, or an
// empty list), the first edit writes the default out first, exactly as the
// rail shows it, so nothing moves.

export const DEFAULT_ITEMS = ["trash", "preferences"];

// The default rail as a `sections` list: what resolveSections builds
// without `sections`, from the same settings (`items` unset is Trash and
// Preferences; switched-off items stay listed, as the rail leaves them out
// anyway).
export function defaultSections({ pinned = [], items = DEFAULT_ITEMS, pinnedSize = null, provider = null } = {}) {
  const size = positive(pinnedSize);
  const list = [size ? { apps: strings(pinned), running: true, size } : { apps: strings(pinned), running: true }];
  if (typeof provider === "string" && provider) list.push({ mod: provider });
  list.push({ items: strings(items ?? DEFAULT_ITEMS) });
  return list;
}

// The list the rail's edits start from: `sections` as written, or the
// default written out; null when `sections` is set but isn't a list (the
// rail won't overwrite what you wrote: fix it by hand).
export function sectionsToEdit(raw, defaults = {}) {
  if (raw != null && !Array.isArray(raw)) return null;
  return sectionsSet(raw) ? raw : defaultSections(defaults);
}

// Where Add Section puts its new section, for a click on the one at `pos`:
// after it, but before it when it's an items section (never after items).
export function addAt(list, pos) {
  return readSection(list[pos])?.kind === "items" ? pos : pos + 1;
}

// The list with an empty apps section added for a click at `pos`.
export function withSectionAdded(list, pos) {
  const at = addAt(list, pos);
  return [...list.slice(0, at), { apps: [] }, ...list.slice(at)];
}

// The place of the section that takes in the running apps (the first apps
// section with `running`), or -1.
export function runningAt(list) {
  return list.findIndex((e) => {
    const s = readSection(e);
    return s?.kind === "apps" && s.running;
  });
}

// Whether the section at `pos` can be removed: an apps section that isn't
// the running one, and not the only section left (an empty list would
// bring the default back).
export function removable(list, pos) {
  if (readSection(list[pos])?.kind !== "apps" || pos === runningAt(list)) return false;
  return list.some((e, i) => i !== pos && readSection(e));
}

// The list without the section at `pos`. Its kept apps leave the rail's
// lists: running ones show among the running apps (or in a later section
// that keeps them too).
export function withSectionRemoved(list, pos) {
  return list.filter((_e, i) => i !== pos);
}

// The rail's right-click menu for a click at `pos` (a part's `pos`):
// { add, remove }, each the settings write it makes ({ block, key, value })
// or null. `inside` is false for a line, which offers only Add Section.
// `defaults` are the settings the default is built from (resolveSections').
export function sectionMenu(raw, defaults, pos, inside = true) {
  const list = sectionsToEdit(raw, defaults);
  if (!list || !Number.isInteger(pos) || pos < 0 || pos >= list.length) return { add: null, remove: null };
  const write = (value) => ({ block: "rail", key: "sections", value });
  return { add: write(withSectionAdded(list, pos)), remove: inside && removable(list, pos) ? write(withSectionRemoved(list, pos)) : null };
}

// Where the right-click menu opens, as an app's does: a copy of
// mods/apps/apps.js's menuFrame (mods can't import each other; the two
// must match, test/pop-frame.test.js checks).
export const MENU_WIDTH = 220;
export function menuFrame(anchor, side = "left") {
  const width = MENU_WIDTH;
  if (side === "right") return { frame: { x: anchor.x - 6 - width, y: anchor.y, width, height: 40 }, fit: "start" };
  if (side === "bottom") return { frame: { x: anchor.x, y: anchor.y - 6 - 40, width, height: 40 }, fit: "end" };
  return { frame: { x: anchor.x + anchor.width + 6, y: anchor.y, width, height: 40 }, fit: "start" };
}

// The `items` setting (mods' names, for the rail's end) as mods drawn in
// the rail's place, an icon's size. Anything but a name is dropped.
// Items get what the spec promises rail mods (size "icon" and the app
// icon's shape, as the apps mod's routedProps gives), plus the rail's
// frame and side.
export function endItems(items, frame, icon, side = "left") {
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
      },
    }));
}

// On a left rail, how far right of center its icons (and their dots)
// sit, in points: Robb's eye, against the screen's edge.
export const LEFT_NUDGE = 2;

// Space between icons, as in the Dock: 2 at the standard size.
export const gap = (icon) => Math.round(icon / 20);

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
