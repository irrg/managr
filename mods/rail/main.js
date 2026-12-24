// Rail: a container mod at the edge of the screen, with its settings
// (side, length, position, margin, icon_size, hidden, autohide,
// sections, small_icons). A surface, all JS: Managr opens it at launch and
// gives the window (clear, over other windows, on every space) and the
// facts and verbs; this mod places itself on an edge of the main screen,
// draws its panel (the `rail` surface: radius, edge, shadow), changes its
// icon size when its inner edge is dragged, and shows its sections in
// order, lines between: each a mod embedded in it (the apps mod for apps,
// small item mods, or any mod; see rail.js). Without `sections`, the
// default from the settings before them: the pinned apps and the running
// ones, then `items` (a spaces provider's mod between, while one is on).
// It draws nothing of theirs. A right-click outside the apps opens its
// section menu (Add Section, Remove Section) in the app menu's pop-up.
import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { popsOut } from "managr/ui";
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
  LEFT_NUDGE,
  glyphSize,
  smallLayout,
  inPairs,
  SIDES,
  STANDARD_ICON,
  popFrame,
  menuFrame,
  sectionMenu,
  DEFAULT_ITEMS,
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
    return resolveSections(settings().sections, { ...this.defaults(), on: modEnabled });
  }

  // What the default rail is built from, without `sections`.
  defaults() {
    const s = settings();
    return {
      pinned: settings("windows").pinned ?? [],
      items: s.items ?? DEFAULT_ITEMS,
      pinnedSize: s.pinned_size,
      provider: provider("spaces"),
    };
  }

  // A right-click on the rail outside its apps (on a line, a section's
  // empty space, an item): Add Section and, inside an apps section that
  // isn't the running one, Remove Section, in the app menu's pop-up beside
  // the pointer. `pos` is the part's (see railParts), checked against the
  // settings as they are now.
  sectionMenuAt(pos, inside, item = null) {
    const r = this.at ?? this.frame;
    if (!r || !this.resolved().sections.some((x) => x.pos === pos)) return;
    // On an item that opens as a window: Open as Window, first.
    const menu = { ...sectionMenu(settings().sections, this.defaults(), pos, inside), open: item && popsOut(item) ? item : null };
    if (!menu.add && !menu.remove && !menu.open) return;
    const p = pointer();
    const side = this.side();
    const anchor = side === "bottom" ? { x: Math.round(p.x), y: r.y, width: 1, height: r.height } : { x: r.x, y: Math.round(p.y), width: r.width, height: 1 };
    const { frame: at, fit } = menuFrame(anchor, side, theme().component.menu.width);
    openSurface("app-menu", { frame: at, key: "app-menu", fit, props: { section: menu, at, fit } });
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
    const frame = railFrame(main.visible, { side, icon: this.icon, length: s.length, position: s.position, margin: s.margin, trim: this.trim });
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
    // Where it is (shown, not slid out), for what sits beside it: setup's
    // card follows it.
    if (JSON.stringify(frame) !== JSON.stringify(this.frame) || side !== this.sharedSide) {
      this.sharedSide = side;
      share("rail.frame", { ...frame, side });
    }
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
    const icon = this.icon;
    const trim = wholeIconsTrim(len + this.trim, icon + gap(icon), gap(icon));
    if (Math.abs(trim - this.trim) <= 0.5) return;
    this.trim = trim;
    if (this.place()) cx.notify();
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
      const { frame: at, fit } = popFrame(anchor, side, theme().component.card.width);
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

  // The pointer moved with a drag on: the icon size, the length,
  // or a section's size.
  dragged(cx) {
    const d = this.drag;
    const s = settings();
    const side = this.side();
    const p = pointer();
    const icon = this.icon;
    const pitch = icon + gap(icon);
    if (d.kind === "edge") {
      const size = resized(d.icon, outwardBy(d.from, p, side));
      if (size === this.icon) return;
      // A set length keeps the same icons: it scales with them.
      if (typeof s.length === "number") setSetting("length", Math.round((s.length * size) / this.icon));
      this.icon = size;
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

  // The `rail` surface's look: its edge and shadow (mod.json, yours over
  // it), and its corners: yours (the `surface` setting's radius), else the
  // theme's rail.radius.
  look() {
    const t = theme();
    const own = settings().surface;
    const s = surface("rail") ?? { edge: true, shadow: true };
    return { ...s, radius: typeof own?.radius === "number" && own.radius >= 0 ? own.radius : t.component.rail.radius };
  }

  render() {
    const t = theme();
    const c = t.component;
    const side = this.side();
    const flat = side === "bottom";
    const s = settings();
    const icon = this.icon;
    const thick = this.frame ? (flat ? this.frame.height : this.frame.width) : thickness(icon);
    const resolved = this.resolved();
    // Lines between the sections, inset by the rail's padding, rail.gap
    // from what's on either side (the body's gap between parts included).
    const lineRoom = Math.max(0, c.rail.gap - gap(icon));
    const inset = thick - 2 * c.rail.padding;
    const drawn = (key) => (flat ? div().h(inset).w(c.line.width).mx(lineRoom) : div().w(inset).h(c.line.width).my(lineRoom)).id(key).flex_none().bg(t.border);
    // Right-click: the section menu, for the part's section (`inside`: a
    // section's own space, not a line). App icons stop it for their own.
    const menuOn = (el, pos, inside) =>
      el.on_mouse_down("right", (_e, cx) => {
        cx.stop_propagation();
        this.sectionMenuAt(pos, inside);
      });
    // A line's target for the menu: the line with its margins.
    const lineBox = (c) => (flat ? div().h_full().self_stretch() : div().w_full()).id(`div-${c.key}`).flex_none().flex().items_center().justify_center().child(drawn(c.key));
    // A line after an apps section's kept apps drags to size them (a wider
    // target than the line itself).
    const divider = (c) => {
      if (!c.sizes) return menuOn(lineBox(c), c.pos, false);
      const target = flat ? div().h_full().self_stretch().cursor_ew_resize() : div().w_full().cursor_ns_resize();
      return target
        .id(`drag-${c.key}`)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        // Lit under the pointer, as the rail's edges are.
        .rounded(t.radius.sm)
        .hover((st) => st.bg(t.hover))
        .on_mouse_down("left", (_e, cx) => {
          cx.stop_propagation();
          this.press("section", { index: c.sizes.index, source: resolved.source });
        })
        .on_mouse_down("right", (_e, cx) => {
          cx.stop_propagation();
          this.sectionMenuAt(c.pos, false);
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
    const glyph = glyphSize(icon);
    const small = smallLayout(s.small_icons, icon);
    // A small icon's mod when wrapped: sized outright, as its lines across
    // the rail have no size of their own.
    const bare = (c) =>
      Mod(c.mod, c.key, JSON.stringify(c.props))
        .flex_none()
        .when(flat, (el) => el.h(glyph))
        .when(!flat, (el) => el.w(glyph));
    // An item: hovering (or clicking) opens its card. Items that act on a
    // click themselves (Trash opens the Trash) stop it.
    const item = (it, pos) =>
      div()
        .id(`card-${it.mod}`)
        .on_mouse_down("right", (_e, cx) => {
          cx.stop_propagation();
          // Its card doesn't open over the menu.
          this.pendingItem = null;
          this.sectionMenuAt(pos, true, it.mod);
        })
        .flex_none()
        // The app icon's corners (a proportion of the icon size, a
        // setting) light on hover, and while its card is open.
        .rounded(Math.round(glyph * 0.175)) // literal: macOS's app icon corner, 17.5% of its side
        .hover((st) => st.bg(t.hover))
        .when(this.lit === it.mod, (el) => el.bg(t.selected))
        .on_mouse_move((e, cx) => this.card(it.mod, e.bounds, false, cx))
        .on_hover((h) => {
          if (!h && this.pendingItem === it.mod) this.pendingItem = null;
        })
        // A click has no bounds of its own: where the pointer last rested.
        .on_click((_e, cx) => this.card(it.mod, this.itemAt?.[it.mod], true, cx))
        .child(small === "row" ? mod(it) : bare(it));
    const gapOf = gap(glyph);
    // An items section as drawn: in a row, in twos across the rail (columns
    // on the bottom, rows on a side).
    const itemsOf = (c) => {
      const all = c.items.map((x) => item(x, c.pos));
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
    // Each section scrolls on its own; items scroll only when sized.
    const part = (c) => {
      if (c.line) return divider(c);
      // Items sized: a scroll box, up to their size.
      if (c.items) return menuOn(fits(upTo(scroller(c.key), c.size)), c.pos, true).children(itemsOf(c));
      // A mod as long as it draws: in a box of its own for the menu.
      if (c.clips) return menuOn((flat ? mod(c) : div().w_full().flex_none().child(mod(c))).id(`clip-${c.key}`), c.pos, true);
      const box = menuOn(scroller(c.key), c.pos, true).child(mod(c));
      // The running apps: measured, so the rail ends them on a whole icon.
      if (c.grow) return box.flex_1().on_size_change((size, cx) => this.measured(flat ? size.width : size.height, cx));
      // A mod's own length.
      if (c.length) return along(box, c.length).flex_none();
      // The running section's kept apps: their size, or all of them.
      if (c.kept && c.section.running) return c.size ? along(box, c.size).flex_none() : box.flex_shrink_0();
      // Other kept apps fit, up to their size.
      return fits(c.size ? upTo(box, c.size) : box);
    };
    const parts = [];
    for (const c of railParts(resolved.sections, this.window, icon, side, this.frame, small, (name) => modLength(name))) {
      // Unsized items sit in the rail itself, as before: never scrolling.
      if (c.items && !c.size) parts.push(...itemsOf(c));
      else parts.push(part(c));
    }
    // The inner edge (facing the screen's middle): press, then follow the
    // pointer anywhere on screen: the icons grow a step at a time.
    // The edges stop where the panel's corners curve (the panel clips to
    // its rectangle, not its rounding), so their light stays inside it.
    const look = this.look();
    const curve = look.radius;
    // Sized outright, not by insets alone: the pointer's resize arrow
    // didn't show over strips sized by their insets.
    const across = this.frame ? this.frame.width : thick;
    const alongLen = this.frame ? this.frame.height : 0;
    const strip = (len) => Math.max(0, len - 2 * curve);
    // The grab strips are the rail's padding wide.
    const grab = c.rail.padding;
    let handle = div().id("resize").absolute().hover((st) => st.bg(t.hover));
    handle = flat
      ? handle.top(0).left(curve).w(strip(across)).h(grab).cursor_ns_resize()
      : (side === "right" ? handle.left(0) : handle.right(0)).top(curve).h(strip(alongLen)).w(grab).cursor_ew_resize();
    handle = handle.on_mouse_down("left", (_e, cx) => {
      cx.stop_propagation();
      this.press("edge");
    });
    // The ends drag the rail's length, from whichever end is free: one end
    // at the start or the end of its edge, both when centered.
    const position = s.position ?? "center";
    const end = (atEnd) => {
      // Lit while the pointer is on it, as the inner edge is.
      let el = div().id(atEnd ? "length-end" : "length-start").absolute().hover((st) => st.bg(t.hover));
      el = flat
        ? (atEnd ? el.right(0) : el.left(0)).top(curve).h(strip(alongLen)).w(grab).cursor_ew_resize()
        : (atEnd ? el.bottom(0) : el.top(0)).left(curve).w(strip(across)).h(grab).cursor_ns_resize();
      return el.on_mouse_down("left", (_e, cx) => {
        cx.stop_propagation();
        this.press("length", { end: atEnd });
      });
    };
    // The rail's padding at its ends; across the bottom, half the rail's
    // spare thickness at each end.
    const pad = Math.round((thick - icon) / 2);
    const body = (flat ? h_flex().px(pad) : v_flex().py(c.rail.padding))
      .size_full()
      // Centered, then nudged right on the left edge (padding twice the
      // nudge moves the center by it).
      .when(side === "left", (el) => el.pl(2 * LEFT_NUDGE))
      .items_center()
      // Between icons as in the Dock (gap: 2 at 40 pt).
      .gap(gap(icon))
      .children(parts);
    // The `rail` surface's look, without glass: a solid fill, rounded, an
    // outline for its edge, the design's one shadow.
    const panel = (flat ? h_flex() : v_flex())
      .id("rail")
      .relative()
      .size_full()
      .overflow_hidden()
      .rounded(look.radius)
      .bg(t.rail)
      .font_family(t.font)
      .when(look.edge, (el) => el.border(c.line.width).border_color(t.border))
      // literal: the design's one shadow (§5); elements only have presets
      .when(look.shadow, (el) => el.shadow_md());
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
          .when(position !== "start", (el) => el.child(end(false)))
          .when(position !== "end", (el) => el.child(end(true)))
          .child(handle),
      );
  }
}
