// Rail: a container mod at the edge of the screen, with its settings
// (side, length, position, margin, icon_size, wide, hidden, autohide,
// sections, small_icons). A surface, all JS: Managr opens it at launch and
// gives the window (clear, over other windows, on every space) and the
// facts and verbs; this mod places itself on an edge of the main screen,
// draws its panel (the `rail` surface: radius, edge, shadow), changes its
// icon size when its inner edge is dragged, and shows its sections in
// order, lines between: each a mod embedded in it (the apps mod for apps,
// small item mods, or any mod; see rail.js). Without `sections`, the
// default from the settings before them: the pinned apps and the running
// ones, then `items` (a spaces provider's mod between, while one is on).
// It draws nothing of theirs.
import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { theme, screens, pointer, setFrame, setVisible, settings, setSetting, openSurface, openSurfaceKey, shared, share, surface, ignoreMouse, modEnabled, modLength, provider } from "managr";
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
  resolveSections,
  railParts,
  withSize,
  hiddenFrame,
  slideFrame,
  slideStep,
  touchesEdge,
  inside,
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
} from "./rail.js";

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
    this.place();
    // Each second: the screens (a resolution, the Dock) and the settings.
    this.onKey = JSON.stringify(this.resolved().sections);
    cx.timer.every(1000, (cx) => {
      if (!this.drag) this.icon = snapIcon(settings().icon_size);
      // A mod switched on or off (a section's, an item, a spaces
      // provider): drawn again.
      const on = JSON.stringify(this.resolved().sections);
      const changed = on !== this.onKey;
      this.onKey = on;
      if (this.place() || changed) cx.notify();
    });
    cx.timer.every(WATCH, (cx) => this.watch(cx));
  }

  // Auto-hide: back when the pointer touches the rail's edge of the
  // screen, out again a moment after it leaves the rail; it slides.
  watch(cx) {
    const s = settings();
    this.shown = s.autohide ? this.wanted() : true;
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

  // The sections, from the settings (see resolveSections): a switched-off
  // mod isn't drawn (nor loaded) anywhere.
  resolved() {
    const s = settings();
    return resolveSections(s.sections, {
      pinned: settings("windows").pinned ?? [],
      items: s.items ?? ["trash", "preferences"],
      pinnedSize: s.pinned_size,
      provider: provider("spaces"),
      on: modEnabled,
    });
  }

  // The running section (null: none), which takes what's left.
  runningSection() {
    return this.resolved().sections.find((x) => x.kind === "apps" && x.running) ?? null;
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

  // The running section's kept apps' size: its `size`, or on the wide
  // rail all of them when the running apps keep a few rows (widePinned).
  pinnedSize() {
    const run = this.runningSection();
    if (!run) return null;
    if (!this.wide()) return run.size;
    const icon = this.iconSize();
    const pitch = icon + gap(icon);
    // Natural size until both are measured, so it doesn't shrink for a frame.
    if (this.pinnedLen == null || this.spaceLen == null) return null;
    const shared = this.pinnedLen + this.spaceLen;
    return widePinned(pitch * this.rows(run) - gap(icon), run.size, shared, pitch, gap(icon));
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
    if (!now && this.pendingItem === name) return;
    this.pendingItem = name;
    const anchor = { x: this.window.x + bounds.x, y: this.window.y + bounds.y, width: bounds.width, height: bounds.height };
    const side = this.side();
    const open = () => {
      if (this.pendingItem !== name) return;
      const { frame: at, fit } = popFrame(anchor, side);
      share("lit", name);
      openSurface("popover", { frame: at, key: "popover", fit, props: { item: name, anchor, at, fit, side } });
    };
    if (now || openSurfaceKey("popover")) open();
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

  // Rows in an apps section's kept list, for its size when it fits them
  // (a pattern counts as one).
  rows(section) {
    return Math.max(1, section?.apps?.length ?? 0);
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
      // An apps section's kept apps, by the line after them: whole icons.
      const sec = this.resolved().sections.find((x) => x.kind === "apps" && x.index === d.index);
      if (!sec) return;
      const natural = pitch * this.rows(sec);
      const now = sec.size ?? null;
      const start = Math.min(typeof now === "number" ? now : natural, natural);
      d.start ??= start;
      const size = sectionSize(true, d.at, d.start, this.along(p), pitch, natural, gap(icon));
      if (size === now) return;
      // Without `sections`, the default's size stays `pinned_size`.
      if (d.source === "pinned") setSetting("pinned_size", size);
      else if (Array.isArray(s.sections)) setSetting("sections", withSize(s.sections, d.index, size));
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
    const resolved = this.resolved();
    // Lines between the sections, inset.
    const drawn = (key) => (flat ? div().h(thick - 16).w(1).mx(6) : div().w(thick - 8).h(1).my(6)).id(key).flex_none().bg(line);
    // A line after an apps section's kept apps drags to size them (a wider
    // target than the line itself); not on the wide rail, which sizes its
    // sections itself.
    const divider = (c) => {
      if (!c.sizes || wide) return drawn(c.key);
      const target = flat ? div().h_full().self_stretch().cursor_ew_resize() : div().w_full().cursor_ns_resize();
      return target
        .id(`drag-${c.key}`)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        // Lit under the pointer, as the rail's edges are.
        .rounded(3)
        .hover((st) => st.bg(withAlpha(t.fg, 0.12)))
        .on_mouse_down("left", (_e, cx) => {
          cx.stop_propagation();
          this.press("section", { index: c.sizes.index, source: resolved.source });
        })
        .child(drawn(c.key));
    };
    const mod = (c) => {
      const el = Mod(c.mod, c.key, JSON.stringify(c.props)).flex_none();
      // Across the bottom, a mod is only as tall as it draws: centered in
      // the rail's height, not at its top.
      return flat ? div().h_full().flex_none().flex().items_center().child(el) : el.w_full();
    };
    // The small icons' layout (row or wrap), and their size.
    const glyph = glyphSize(icon, wide);
    const small = smallLayout(s.small_icons, icon, wide, side);
    // A small icon's mod when wrapped: sized outright, as its lines across
    // the rail have no size of their own.
    const bare = (c) =>
      Mod(c.mod, c.key, JSON.stringify(c.props))
        .flex_none()
        .when(flat, (el) => el.h(glyph))
        .when(!flat, (el) => el.w(glyph));
    // An item: hovering (or clicking) opens its card. Items that act on a
    // click themselves (Trash opens the Trash) stop it.
    const item = (c) =>
      div()
        .id(`card-${c.mod}`)
        .flex_none()
        // The app icon's shape lights on hover and while its card is open.
        .rounded(Math.round(glyph * 0.175))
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
    // An items section as drawn: in a row, in twos across the rail (columns
    // on the bottom, rows on a side), or wide, in a row across it.
    const itemsOf = (c) => {
      const all = c.items.map(item);
      if (wide) return [h_flex().w_full().px(Math.round((thickness(icon) - icon) / 2)).gap(Math.round(icon / 20)).children(all)];
      if (small !== "wrap") return all;
      return flat
        ? [h_flex().flex_none().items_start().gap(gapOf).children(inPairs(all).map((two) => v_flex().gap(gapOf).children(two)))]
        : [v_flex().flex_none().w(2 * glyph + gapOf).gap(gapOf).children(inPairs(all).map((two) => h_flex().gap(gapOf).children(two)))];
    };
    // A section's scroll box: down a side, across the bottom.
    const scroller = (key) => (flat ? h_flex().id(`scroll-${key}`).overflow_x_scroll().h_full().min_w(0) : v_flex().id(`scroll-${key}`).overflow_y_scroll().w_full().min_h(0)).items_center();
    const along = (el, n) => (flat ? el.w(n) : el.h(n));
    const upTo = (el, n) => (flat ? el.max_w(n) : el.max_h(n));
    // With no running section, nothing takes what's left: the sections
    // fit, and give way (scrolling) when the rail is too short for them.
    const hasRunning = resolved.sections.some((x) => x.kind === "apps" && x.running);
    const fits = (el) => (hasRunning ? el.flex_shrink_0() : el);
    // The running section's kept apps' size (widePinned when wide).
    this.pinnedDrawn = this.pinnedSize();
    // Each section scrolls on its own; items scroll only when sized.
    const part = (c) => {
      if (c.line) return divider(c);
      // Items sized: a scroll box, up to their size.
      if (c.items) return fits(upTo(scroller(c.key), c.size)).children(itemsOf(c));
      if (c.clips) return mod(c);
      const box = scroller(c.key).child(mod(c));
      // The running apps: measured, so the rail ends them on a whole icon.
      if (c.grow) return box.flex_1().on_size_change((size, cx) => this.measured(flat ? size.width : size.height, cx));
      // A mod's own length.
      if (c.length) return along(box, c.length).flex_none();
      if (c.kept && c.section.running) {
        // The running section's kept apps: measured too, for the room they
        // share with the running ones on the wide rail.
        const el = box.on_size_change((size, cx) => {
          this.pinnedLen = flat ? size.width : size.height;
          if (this.wide()) this.shared(cx);
        });
        return this.pinnedDrawn ? along(el, this.pinnedDrawn).flex_none() : el.flex_shrink_0();
      }
      // Other kept apps fit, up to their size.
      return fits(c.size ? upTo(box, c.size) : box);
    };
    const parts = [];
    for (const c of railParts(resolved.sections, this.window, icon, side, wide, this.frame, small, (name) => modLength(name))) {
      // Unsized items sit in the rail itself, as before: never scrolling.
      if (c.items && !c.size) parts.push(...itemsOf(c));
      else parts.push(part(c));
    }
    // The inner edge (facing the screen's middle): press, then follow the
    // pointer anywhere on screen: the icons grow a step at a time, and on a
    // side, past the largest size the rail goes wide (and back in, narrow).
    // The edges stop where the panel's corners curve (the panel clips to
    // its rectangle, not its rounding), so their light stays inside it.
    const curve = (surface("rail") ?? { radius: 12 }).radius;
    // Sized outright, not by insets alone: the pointer's resize arrow
    // didn't show over strips sized by their insets.
    const across = this.frame ? this.frame.width : thick;
    const alongLen = this.frame ? this.frame.height : 0;
    const strip = (len) => Math.max(0, len - 2 * curve);
    let handle = div().id("resize").absolute().hover((st) => st.bg(withAlpha(t.fg, 0.12)));
    handle = flat
      ? handle.top(0).left(curve).w(strip(across)).h(6).cursor_ns_resize()
      : (side === "right" ? handle.left(0) : handle.right(0)).top(curve).h(strip(alongLen)).w(6).cursor_ew_resize();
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
        ? (atEnd ? el.right(0) : el.left(0)).top(curve).h(strip(alongLen)).w(6).cursor_ew_resize()
        : (atEnd ? el.bottom(0) : el.top(0)).left(curve).w(strip(across)).h(6).cursor_ns_resize();
      return el.on_mouse_down("left", (_e, cx) => {
        cx.stop_propagation();
        this.press("length", { end: atEnd });
      });
    };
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
      .children(parts);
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
