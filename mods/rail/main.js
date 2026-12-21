// Rail: a container mod at the edge of the screen, with its settings
// (side, length, position, margin, icon_size, wide, hidden, autohide,
// items, small_icons). A surface, all JS: Managr opens it at launch and gives the
// window (clear, over other windows, on every space) and the facts and
// verbs; this mod places itself on an edge of the main screen, draws its
// panel (the `rail` surface: radius, edge, shadow), changes its icon size
// when its inner edge is dragged, and shows pinned apps, this space's apps,
// the spaces and, at its end, the mods `items` names. It draws nothing of
// theirs.
import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { theme, screens, pointer, setFrame, setVisible, settings, setSetting, setGaps, apps, spaces, openSurface, openSurfaceKey, shared, share, windowEngineStatus, surface, ignoreMouse } from "managr";
import {
  railFrame,
  resized,
  outwardBy,
  draggedLength,
  sectionSize,
  snapIcon,
  thickness,
  gap,
  withAlpha,
  sections,
  endItems,
  hiddenFrame,
  slideFrame,
  slideStep,
  touchesEdge,
  inside,
  gapsFor,
  roomFor,
  padded,
  wholeIconsTrim,
  widePinned,
  LEFT_NUDGE,
  glyphSize,
  smallLayout,
  inPairs,
  SIDES,
  STANDARD_ICON,
  popFrame,
  railItems,
  bandLines,
  keepout,
} from "./rail.js";

// The menu bar's card is open: other icons take over only when rested on.
function menuCardOpen() {
  const aim = shared("aim");
  return Boolean(aim) && openSurfaceKey("popover") === aim.mod;
}
const over = (r) => {
  const p = pointer();
  return p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height;
};

// On the way to the menu bar's open card: other icons let the pointer pass.
function passing() {
  const aim = shared("aim");
  if (!aim || openSurfaceKey("popover") !== aim.mod) return false;
  const p = pointer();
  const r = aim.path;
  return p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height;
}

// How long the pointer rests on an item before its card opens.
const HOVER = 150;

// Auto-hide: how often it checks the pointer, and how long the pointer is
// away before the rail slides out.
const WATCH = 33;
const AWAY = 500;

export default class Rail extends View {
  init(_props, cx) {
    this.icon = snapIcon(settings().icon_size);
    this.drag = null;
    this.placedFor = "";
    this.frame = null;
    // What comes off the rail's length so this space's apps end on a
    // whole icon (measured after layout, so it settles a frame later).
    this.trim = 0;
    // Auto-hide: whether it should show, how much of it does (0 hidden, 1
    // shown; it slides), and since when the pointer has been away.
    this.shown = !settings().autohide;
    this.reveal = this.shown ? 1 : 0;
    this.awaySince = null;
    this.visible = true;
    this.bands = new Set();
    this.place();
    // Each second: the screens (a resolution, the Dock) and the settings.
    cx.timer.every(1000, (cx) => {
      if (!this.drag) this.icon = snapIcon(settings().icon_size);
      if (this.place()) cx.notify();
    });
    cx.timer.every(WATCH, (cx) => this.watch(cx));
  }

  // Auto-hide: back when the pointer touches the rail's edge of the
  // screen, out again a moment after it leaves the rail; it slides.
  watch(cx) {
    const s = settings();
    this.shown = s.autohide ? this.wanted() : true;
    // Items that draw a band (they say so through shared()).
    const bands = railItems(settings().items, settings("menubar").place).filter((n) => shared(`band:${n}`));
    if (bands.join() !== [...(this.bands ?? [])].join()) {
      this.bands = new Set(bands);
      cx.notify();
    }
    // The item whose card is open stays lit.
    const lit = shared("lit");
    if (lit !== this.lit) {
      this.lit = lit;
      cx.notify();
    }
    // Clicks pass through the clear room around the rail (its shadow's),
    // not while dragging (the release has to land here).
    const over = Boolean(this.drag) || (Boolean(this.at) && inside(pointer(), this.at));
    if (over !== this.over) {
      this.over = over;
      ignoreMouse(!over);
    }
    const reveal = slideStep(this.reveal, this.shown ? 1 : 0);
    if (reveal !== this.reveal) {
      this.reveal = reveal;
      if (this.place()) cx.notify();
    }
  }

  // Whether the auto-hidden rail should show now: the pointer at its edge,
  // or on it, or something of it still open (a popover, a menu, a drag).
  wanted() {
    const main = screens().find((s) => s.main);
    if (!main || !this.frame || this.drag) return this.shown;
    const p = pointer();
    if (!this.shown) {
      this.awaySince = null;
      return touchesEdge(p, this.frame, main.visible, this.side());
    }
    // On it, or still at the screen's edge beside it (its margin is room
    // the pointer can rest in), or something of it still open.
    if (inside(p, this.frame) || touchesEdge(p, this.frame, main.visible, this.side()) || openSurfaceKey("popover") || openSurfaceKey("app-menu") || shared("app-drag")) {
      this.awaySince = null;
      return true;
    }
    this.awaySince ??= Date.now();
    return Date.now() - this.awaySince < AWAY;
  }

  // The icon size in use: always the standard size when wide.
  iconSize() {
    return this.wide() ? STANDARD_ICON : this.icon;
  }

  // Names beside the icons (the wide rail), on a side.
  wide() {
    return Boolean(settings().wide) && this.side() !== "bottom";
  }

  // Which screen edge it's on (the `side` setting).
  side() {
    const s = settings().side;
    return SIDES.includes(s) ? s : "left";
  }

  // Sets the window's frame when the screen or a setting changed. True if
  // it did.
  place() {
    const main = screens().find((s) => s.main);
    if (!main) return false;
    const s = settings();
    const side = this.side();
    const frame = railFrame(main.visible, { side, icon: this.iconSize(), length: s.length, position: s.position, margin: s.margin, wide: this.wide(), trim: this.trim });
    // Switched off: the window goes (and comes back when switched on).
    const visible = !s.hidden;
    if (visible !== this.visible) {
      this.visible = visible;
      setVisible(visible);
    }
    // Auto-hidden: slid out past its edge, partway while it moves.
    const at = this.reveal >= 1 ? frame : slideFrame(hiddenFrame(frame, main.visible, side), frame, this.reveal);
    // Rift keeps windows clear of it (not when it's off or hides itself).
    const gaps = gapsFor(frame, side, s.margin, Boolean(s.hidden || s.autohide));
    const gapKey = JSON.stringify(gaps);
    if (gapKey !== this.gapsFor) {
      this.gapsFor = gapKey;
      setGaps(gaps.left, gaps.right, gaps.bottom);
    }
    // Where the rail is for good, for the Menu Bar mod's bar to keep clear of.
    const out = keepout(frame, Boolean(s.hidden), Boolean(s.autohide));
    const outKey = JSON.stringify(out);
    if (outKey !== this.keepoutFor) {
      this.keepoutFor = outKey;
      share("rail:frame", out);
    }
    // The window: the rail with room around it for its shadow.
    const room = roomFor(side, s.margin);
    const key = JSON.stringify([at, room]);
    if (key === this.placedFor) return false;
    this.placedFor = key;
    this.frame = frame;
    this.at = at;
    this.room = room;
    this.window = padded(frame, room);
    setFrame(padded(at, room));
    return true;
  }

  // This space's apps' area laid out `len` long: the rail gives up the
  // part of an icon that would show, the same on every space.
  measured(len, cx) {
    this.spaceLen = len;
    // Wide, the rail fills its edge: no trim, and the room goes to the
    // pinned apps first (pinnedSize).
    if (this.wide()) return this.shared(cx);
    const icon = this.iconSize();
    const trim = wholeIconsTrim(len + this.trim, icon + gap(icon), gap(icon));
    if (Math.abs(trim - this.trim) <= 0.5) return;
    this.trim = trim;
    if (this.place()) cx.notify();
  }

  // The pinned apps' size: `pinned_size`, or on the wide rail all of them
  // when this space's apps keep a few rows (widePinned).
  pinnedSize() {
    if (!this.wide()) return settings().pinned_size;
    const icon = this.iconSize();
    const pitch = icon + gap(icon);
    // Natural size until both are measured, so it doesn't shrink for a frame.
    if (this.pinnedLen == null || this.spaceLen == null) return null;
    const shared = this.pinnedLen + this.spaceLen;
    return widePinned(pitch * this.rows(true) - gap(icon), settings().pinned_size, shared, pitch, gap(icon));
  }

  // The room the pinned apps and this space's apps share changed: drawn
  // again if the pinned apps' size changes with it.
  shared(cx) {
    if (this.pinnedSize() !== this.pinnedDrawn) cx.notify();
  }

  // A rail item's card (its mod, in a popover beside it): after resting
  // on it a moment (at once if a popover is open), or at once on a click.
  card(name, bounds, now, cx) {
    if (!bounds || !this.window) return;
    this.itemAt = { ...this.itemAt, [name]: bounds };
    if (!now && passing()) return;
    if (!now && this.pendingItem === name) return;
    this.pendingItem = name;
    const anchor = { x: this.window.x + bounds.x, y: this.window.y + bounds.y, width: bounds.width, height: bounds.height };
    const side = this.side();
    const open = () => {
      if (this.pendingItem !== name) return;
      // Passing over it on the way to the menu bar's card doesn't count.
      if (!now && menuCardOpen() && !over(anchor)) return;
      const { frame: at, fit } = popFrame(anchor, side);
      share("lit", name);
      share("aim", null); // another card: no path to the menu bar's
      openSurface("popover", { frame: at, key: "popover", fit, props: { item: name, anchor, at, fit, side } });
    };
    if (now || (openSurfaceKey("popover") && !menuCardOpen())) open();
    else cx.timer.after(HOVER, open);
  }

  // Where the pointer is along the rail (y on a side, x on the bottom).
  along(p) {
    return this.side() === "bottom" ? p.x : p.y;
  }

  // A drag started on the inner edge, an end, or a section's line.
  press(kind, extra = {}) {
    const p = pointer();
    this.drag = { kind, from: p, at: this.along(p), icon: this.icon, ...extra };
  }

  // Rows in a section (`pinned`: pinned apps and running all-spaces ones;
  // else the spaces), for its size when it fits them.
  rows(pinned) {
    if (!pinned) return Math.max(1, (spaces() ?? []).length);
    const w = settings("windows");
    const list = w.pinned ?? [];
    const running = new Set(apps().map((a) => a.bundle));
    return Math.max(1, list.length + (w.all_spaces ?? []).filter((b) => running.has(b) && !list.includes(b)).length);
  }

  // The pointer moved with a drag on: the icon size (or wide), the length,
  // or a section's size.
  dragged(cx) {
    const d = this.drag;
    const s = settings();
    const side = this.side();
    const p = pointer();
    const icon = this.iconSize();
    const pitch = icon + gap(icon);
    if (d.kind === "edge") {
      const r = resized(d.icon, outwardBy(d.from, p, side), this.wide(), side !== "bottom");
      if (!r) return;
      if (r.wide !== undefined) {
        setSetting("wide", r.wide);
        // Goes on from the new width.
        this.drag = { ...d, from: p, icon: this.icon };
      } else if (r.size !== this.icon) {
        // A set length keeps the same icons: it scales with them.
        if (typeof s.length === "number") setSetting("length", Math.round((s.length * r.size) / this.icon));
        this.icon = r.size;
      } else return;
    } else if (d.kind === "length") {
      const main = screens().find((x) => x.main);
      if (!main || !this.frame) return;
      const flat = side === "bottom";
      const m = typeof s.margin === "number" ? s.margin : 5;
      const start = flat ? this.frame.x : this.frame.y;
      const len = flat ? this.frame.width : this.frame.height;
      const avail = (flat ? main.visible.width : main.visible.height) - 2 * m;
      const length = draggedLength(s.position ?? "center", d.end, this.along(p), start, len, avail, pitch);
      if (length === undefined || length === (s.length ?? null)) return;
      setSetting("length", length);
    } else {
      const key = d.pinned ? "pinned_size" : "spaces_size";
      // Spaces are drawn at the glyph size, apps at the icon size.
      const step = d.pinned ? icon : glyphSize(icon, this.wide());
      const pitch = step + gap(step);
      const natural = pitch * this.rows(d.pinned);
      const start = Math.min(typeof s[key] === "number" ? s[key] : natural, natural);
      d.start ??= start;
      const size = sectionSize(d.pinned, d.at, d.start, this.along(p), pitch, natural, gap(step));
      if (size === (s[key] ?? null)) return;
      setSetting(key, size);
    }
    this.place();
    cx.notify();
  }

  // Let go: the icon size is saved (null for the standard size).
  released(cx) {
    const d = this.drag;
    this.drag = null;
    if (d?.kind === "edge" && d.icon !== this.icon) setSetting("icon_size", this.icon === STANDARD_ICON ? null : this.icon);
    cx.notify();
  }

  render() {
    const t = theme();
    const side = this.side();
    const flat = side === "bottom";
    const s = settings();
    const icon = this.iconSize();
    const wide = this.wide();
    const thick = this.frame ? (flat ? this.frame.height : this.frame.width) : thickness(icon);
    const line = withAlpha(t.fg, 0.15);
    // Lines between the sections, inset.
    const drawn = (key) => (flat ? div().h(thick - 16).w(1).mx(6) : div().w(thick - 8).h(1).my(6)).id(key).flex_none().bg(line);
    // The lines after the pinned apps and before the spaces drag to size
    // those sections (a wider target than the line itself).
    const divider = (key) => {
      // Only the pinned apps' line sizes its section (spaces always show
      // whole), and not on the wide rail (it sizes its sections itself).
      if (key !== "line-pinned" || wide) return drawn(key);
      const target = flat ? div().h_full().self_stretch().cursor_ew_resize() : div().w_full().cursor_ns_resize();
      return target
        .id(`drag-${key}`)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        // Lit under the pointer, as the rail's edges are.
        .rounded(3)
        .hover((st) => st.bg(withAlpha(t.fg, 0.12)))
        .on_mouse_down("left", (_e, cx) => {
          cx.stop_propagation();
          this.press("section", { pinned: key === "line-pinned" });
        })
        .child(drawn(key));
    };
    const mod = (c) => {
      const el = Mod(c.mod, c.key, JSON.stringify(c.props)).flex_none();
      // Across the bottom, a mod is only as tall as it draws: centered in
      // the rail's height, not at its top.
      return flat ? div().h_full().flex_none().flex().items_center().child(el) : el.w_full();
    };
    const draw = (c) => (c.line ? divider(c.key) : mod(c));
    // The small icons' layout (row, wrap or storeys), and their size.
    const glyph = glyphSize(icon, wide);
    // The Menu Bar mod's band only while its place is the rail.
    const names = railItems(s.items, settings("menubar").place);
    const small = smallLayout(s.small_icons, icon, wide, side, names.length);
    const ends = endItems(names, this.window, glyph, side, small, wide);
    // A small icon's mod in a compact layout: sized outright, as its lines
    // across the rail have no size of their own.
    const bare = (c) =>
      Mod(c.mod, c.key, JSON.stringify(c.props))
        .flex_none()
        .when(flat, (el) => el.h(glyph))
        .when(!flat, (el) => el.w(glyph));
    // An item at the rail's end: hovering (or clicking) opens its card.
    // Items that act on a click themselves (Trash opens the Trash) stop it.
    // A band (an item drawing several icons, as the menu bar's) handles
    // its own icons' hover and clicks, and is as long as it draws.
    const item = (c) =>
      this.bands.has(c.mod)
        ? (small === "row" ? mod(c) : Mod(c.mod, c.key, JSON.stringify(c.props)).flex_none())
        : div()
        .id(`card-${c.mod}`)
        .flex_none()
        // The app icon's shape lights on hover and while its card is open.
        .rounded(Math.round(glyphSize(icon, wide) * 0.175))
        .hover((st) => st.bg(t.tile))
        .when(this.lit === c.mod, (el) => el.bg(t.tile))
        .on_mouse_move((e, cx) => this.card(c.mod, e.bounds, false, cx))
        .on_hover((h) => {
          if (!h && this.pendingItem === c.mod) this.pendingItem = null;
        })
        // A click has no bounds of its own: where the pointer last rested.
        .on_click((_e, cx) => this.card(c.mod, this.itemAt?.[c.mod], true, cx))
        .child(small === "row" ? mod(c) : bare(c));
    const gapOf = gap(glyph);
    // The items as drawn: in a row, or in twos across the rail (columns on
    // the bottom, rows on a side).
    // A band wraps itself, so it sits between the pairs of the others.
    // A band's icons run on into the items beside it: a line between them.
    const banded = (list, isBand) => {
      const at = new Set(bandLines(list.map(isBand)));
      return list.flatMap((el, i) => (at.has(i) ? [drawn(`line-band-${i}`), el] : [el]));
    };
    const items = () => {
      const all = ends.map(item);
      if (small !== "wrap") return banded(all, (_el, i) => this.bands.has(ends[i].mod));
      const out = [];
      let run = [];
      const flush = () => {
        if (!run.length) return;
        out.push(
          flat
            ? h_flex().flex_none().items_start().gap(gapOf).children(inPairs(run).map((two) => v_flex().gap(gapOf).children(two)))
            : v_flex().flex_none().w(2 * glyph + gapOf).gap(gapOf).children(inPairs(run).map((two) => h_flex().gap(gapOf).children(two))),
        );
        run = [];
      };
      const isBand = [];
      ends.forEach((c, i) => {
        if (!this.bands.has(c.mod)) return run.push(all[i]);
        flush();
        out.push(all[i]);
        isBand[out.length - 1] = true;
      });
      flush();
      return banded(out, (_el, i) => Boolean(isBand[i]));
    };
    // Storeys: on top (on the left on a side), the spaces, a short line,
    // then the items; below, a band (the menu bar's), with a thin line
    // between storeys. As long as the longer storey.
    const storeys = (spacesSection) => {
      const storey = () => (flat ? h_flex().h(glyph).items_center() : v_flex().w(glyph).items_center()).flex_none().gap(gapOf);
      const plain = ends.filter((c) => !this.bands.has(c.mod));
      const banded = ends.filter((c) => this.bands.has(c.mod));
      // Between the spaces and the items: across the storey, inset a little.
      const short = (flat ? div().w(1).h(glyph - 8) : div().h(1).w(glyph - 8)).flex_none().bg(line);
      const top = storey()
        .child(bare(spacesSection))
        .when(plain.length > 0, (el) => el.child(short).children(plain.map(item)));
      if (!banded.length) return top;
      const between = (flat ? div().h(1).w_full() : div().w(1).self_stretch()).flex_none().bg(line);
      return (flat ? v_flex() : h_flex())
        .id("storeys")
        .flex_none()
        .items_start()
        .gap(1)
        .child(top)
        .child(between)
        .child(storey().children(banded.map(item)));
    };
    // The inner edge (facing the screen's middle): press, then follow the
    // pointer anywhere on screen: the icons grow a step at a time, and on a
    // side, past the largest size the rail goes wide (and back in, narrow).
    // The edges stop where the panel's corners curve (the panel clips to
    // its rectangle, not its rounding), so their light stays inside it.
    const curve = (surface("rail") ?? { radius: 12 }).radius;
    // Sized outright, not by insets alone: the pointer's resize arrow
    // didn't show over strips sized by their insets.
    const across = this.frame ? this.frame.width : thick;
    const along = this.frame ? this.frame.height : 0;
    const strip = (len) => Math.max(0, len - 2 * curve);
    let handle = div().id("resize").absolute().hover((st) => st.bg(withAlpha(t.fg, 0.12)));
    handle = flat
      ? handle.top(0).left(curve).w(strip(across)).h(6).cursor_ns_resize()
      : (side === "right" ? handle.left(0) : handle.right(0)).top(curve).h(strip(along)).w(6).cursor_ew_resize();
    handle = handle.on_mouse_down("left", (_e, cx) => {
      cx.stop_propagation();
      this.press("edge");
    });
    // The ends drag the rail's length, from whichever end is free: one end
    // at the start or the end of its edge, both when centered.
    const position = s.position ?? "center";
    const end = (atEnd) => {
      // Lit while the pointer is on it, as the inner edge is.
      let el = div().id(atEnd ? "length-end" : "length-start").absolute().hover((st) => st.bg(withAlpha(t.fg, 0.12)));
      el = flat
        ? (atEnd ? el.right(0) : el.left(0)).top(curve).h(strip(along)).w(6).cursor_ew_resize()
        : (atEnd ? el.bottom(0) : el.top(0)).left(curve).w(strip(across)).h(6).cursor_ns_resize();
      return el.on_mouse_down("left", (_e, cx) => {
        cx.stop_propagation();
        this.press("length", { end: atEnd });
      });
    };
    // Pinned apps, this space's apps and the spaces each scroll on their
    // own (down a side, across the bottom); the items at the end never do.
    const section = (c) => {
      if (c.clips) return mod(c);
      const box = (flat ? h_flex().id(`scroll-${c.key}`).overflow_x_scroll().h_full().min_w(0) : v_flex().id(`scroll-${c.key}`).overflow_y_scroll().w_full().min_h(0))
        .items_center()
        .child(mod(c));
      // This space's apps: measured, so the rail ends them on a whole icon.
      if (c.grow) return box.flex_1().on_size_change((size, cx) => this.measured(flat ? size.width : size.height, cx));
      // The pinned apps: measured too, for the room they share with them.
      const el =
        c.key === "pinned"
          ? box.on_size_change((size, cx) => {
              this.pinnedLen = flat ? size.width : size.height;
              if (this.wide()) this.shared(cx);
            })
          : box;
      return c.size ? (flat ? el.w(c.size) : el.h(c.size)).flex_none() : el.flex_shrink_0();
    };
    // Storeys put the items beside the spaces, in the spaces' place.
    this.pinnedDrawn = this.pinnedSize();
    const parts = sections(this.window, icon, side, wide, { pinned: this.pinnedDrawn }, this.frame, small).map((c) =>
      c.line ? divider(c.key) : c.key === "spaces" && small === "storeys" ? storeys(c) : section(c),
    );
    // A little room at the start, more at the
    // end; half the rail's spare thickness at each end on the bottom.
    const pad = Math.round((thick - icon) / 2);
    const body = (flat ? h_flex().px(pad) : v_flex().pt(6).pb(12))
      .size_full()
      // Centered, then nudged right on the left edge (padding twice the
      // nudge moves the center by it).
      .when(side === "left" && !wide, (el) => el.pl(2 * LEFT_NUDGE))
      .items_center()
      .gap(Math.round(icon / 20))
      .children(parts)
      // The window engine's trouble, when there is any (wide: there's room
      // to say it).
      .when(wide && Boolean(windowEngineStatus()), (el) => el.child(div().w_full().px(16).py(8).text_size(11).text_color(t.dim).child(windowEngineStatus() ?? "")))
      .when(ends.length > 0 && small !== "storeys", (el) =>
        el.child(divider("line-items")).when(wide, (el) => el.child(h_flex().w_full().px(Math.round((thickness(icon) - icon) / 2)).gap(Math.round(icon / 20)).children(ends.map(item)))).when(!wide, (el) => el.children(items())),
      );
    // The `rail` surface's look, without glass:
    // a solid fill, rounded, the palette's border for its edge, a soft
    // shadow (tint is how much color lies over glass: none here).
    const look = surface("rail") ?? { radius: 12, edge: true, shadow: true };
    const panel = (flat ? h_flex() : v_flex())
      .id("rail")
      .relative()
      .size_full()
      .overflow_hidden()
      .rounded(look.radius)
      .bg(t.rail)
      .when(look.edge, (el) => el.border_1().border_color(t.border))
      .when(look.shadow, (el) => el.shadow_lg());
    // In its window, with room around it for the shadow.
    const room = this.room ?? roomFor(side, s.margin);
    return div()
      .size_full()
      .pt(room.top)
      .pr(room.right)
      .pb(room.bottom)
      .pl(room.left)
      .on_window_mouse_move((_e, cx) => {
        if (this.drag) this.dragged(cx);
      })
      .on_window_mouse_up("left", (_e, cx) => {
        if (this.drag) this.released(cx);
      })
      .child(
        panel
          .child(body)
          // The wide rail fills its edge: its ends don't drag.
          .when(!wide && position !== "start", (el) => el.child(end(false)))
          .when(!wide && position !== "end", (el) => el.child(end(true)))
          .child(handle),
      );
  }
}
