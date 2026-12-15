// Rail (next): the Rail as a container mod, to become `rail` when the
// Rust Rail retires, with the Rust Rail's settings (side, length,
// position, margin, icon_size, wide, hidden, autohide, items). A surface, all JS. Managr gives the
// window (clear, over other windows, on every space) and the facts and
// verbs; this mod places itself on an edge of the main screen, draws a
// mostly opaque panel, changes its icon size when its inner edge is
// dragged, and shows spaces, pinned apps, the other running apps and, at
// its end, the mods `items` names. It draws nothing of theirs.
// Open it with: open --env MANAGR_SURFACES=rail-next /Applications/Managr.app
import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { theme, screens, pointer, setFrame, settings, setSetting, setGaps } from "managr";
import { railFrame, dragIcon, snapIcon, thickness, withAlpha, sections, endItems, hiddenFrame, touchesEdge, inside, gapsFor, SIDES, STANDARD_ICON } from "./rail.js";

// Auto-hide: how often it checks the pointer, and how long the pointer is
// away before the rail slides out.
const WATCH = 33;
const AWAY = 600;

export default class RailNext extends View {
  init(_props, cx) {
    this.icon = snapIcon(settings().icon_size);
    this.drag = null;
    this.placedFor = "";
    this.frame = null;
    // Shown, unless auto-hidden; when the pointer left it (auto-hide).
    this.shown = !settings().autohide;
    this.awaySince = null;
    this.place();
    // Each second: the screens (a resolution, the Dock) and the settings.
    cx.timer.every(1000, (cx) => {
      if (!this.drag) this.icon = snapIcon(settings().icon_size);
      if (this.place()) cx.notify();
    });
    cx.timer.every(WATCH, (cx) => this.watch(cx));
  }

  // Auto-hide: back when the pointer touches the rail's edge of the
  // screen, out again a moment after it leaves the rail.
  watch(cx) {
    const s = settings();
    const want = s.autohide ? this.reveal() : true;
    if (want !== this.shown) {
      this.shown = want;
      if (this.place()) cx.notify();
    }
  }

  // Whether the auto-hidden rail shows now.
  reveal() {
    const main = screens().find((s) => s.main);
    if (!main || !this.frame || this.drag) return this.shown;
    const p = pointer();
    if (!this.shown) {
      this.awaySince = null;
      return touchesEdge(p, this.frame, main.visible, this.side());
    }
    if (inside(p, this.frame)) {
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
    const frame = railFrame(main.visible, { side, icon: this.iconSize(), length: s.length, position: s.position, margin: s.margin, wide: this.wide() });
    // Switched off, or auto-hidden: out past its edge.
    const at = s.hidden || !this.shown ? hiddenFrame(frame, main.visible, side) : frame;
    // Rift keeps windows clear of it (not when it's off or hides itself).
    const gaps = gapsFor(frame, side, s.margin, Boolean(s.hidden || s.autohide));
    const gapKey = JSON.stringify(gaps);
    if (gapKey !== this.gapsFor) {
      this.gapsFor = gapKey;
      setGaps(gaps.left, gaps.right, gaps.bottom);
    }
    const key = JSON.stringify(at);
    if (key === this.placedFor) return false;
    this.placedFor = key;
    this.frame = frame;
    setFrame(at);
    return true;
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
    // Lines between the sections, inset as the Rust Rail's are.
    const divider = (key) => (flat ? div().h(icon - 12).w(1).mx(4) : div().w(thick - 8).h(1).my(6)).id(key).flex_none().bg(line);
    const mod = (c) => {
      const el = Mod(c.mod, c.key, JSON.stringify(c.props)).flex_none();
      return flat ? el.h_full() : el.w_full();
    };
    const draw = (c) => (c.line ? divider(c.key) : mod(c));
    // The inner edge (facing the screen's middle): press, then follow the
    // pointer anywhere on screen. Not while wide: its size is fixed.
    let handle = div().id("resize").absolute().hover((st) => st.bg(withAlpha(t.fg, 0.12)));
    handle = flat ? handle.top(0).left(0).w_full().h(6) : side === "right" ? handle.top(0).left(0).w(6).h_full() : handle.top(0).right(0).w(6).h_full();
    handle = handle.on_mouse_down("left", (_e, cx) => {
      cx.stop_propagation();
      const p = pointer();
      this.drag = { x: p.x, y: p.y, icon: this.icon };
    });
    // Pinned apps, this space's apps and the spaces each scroll on their
    // own (down a side, across the bottom); the items at the end never do.
    const section = (c) => {
      const box = (flat ? h_flex().id(`scroll-${c.key}`).overflow_x_scroll().h_full().min_w(0) : v_flex().id(`scroll-${c.key}`).overflow_y_scroll().w_full().min_h(0))
        .items_center()
        .child(mod(c));
      if (c.grow) return box.flex_1();
      return c.size ? (flat ? box.w(c.size) : box.h(c.size)).flex_none() : box.flex_shrink_0();
    };
    const parts = sections(this.frame, icon, side, wide, { pinned: s.pinned_size, spaces: s.spaces_size }).map((c) => (c.line ? divider(c.key) : section(c)));
    const ends = endItems(s.items ?? ["trash", "preferences"], this.frame, icon, side);
    // As the Rust Rail spaces them: a little room at the start, more at the
    // end; half the rail's spare thickness at each end on the bottom.
    const pad = Math.round((thick - icon) / 2);
    const body = (flat ? h_flex().px(pad) : v_flex().pt(6).pb(12))
      .size_full()
      .items_center()
      .gap(Math.round(icon / 20))
      .children(parts)
      .when(ends.length > 0, (el) => el.child(divider("line-items")).children(ends.map(draw)));
    // Away from the screen's edges (a margin, or shorter than the edge), it
    // floats: rounded, with a hairline all round. Flush, only on its inner
    // edge.
    const floats = (typeof s.margin === "number" ? s.margin : 5) > 0;
    let panel = (flat ? h_flex() : v_flex())
      .id("rail-next")
      .relative()
      .size_full()
      .overflow_hidden()
      .bg(withAlpha(t.rail, 0.9))
      .border_color(line);
    panel = floats ? panel.rounded(12).border_1() : flat ? panel.border_t(1) : side === "right" ? panel.border_l(1) : panel.border_r(1);
    return panel
      .on_window_mouse_move((_e, cx) => {
        if (!this.drag) return;
        const icon = dragIcon(this.drag, pointer(), side);
        if (icon !== this.icon) {
          this.icon = icon;
          this.place();
          cx.notify();
        }
      })
      .on_window_mouse_up("left", (_e, cx) => {
        if (this.drag && this.drag.icon !== this.icon) setSetting("icon_size", this.icon);
        this.drag = null;
        cx.notify();
      })
      .child(div().absolute().top(0).left(0).w_full().h(1).bg(withAlpha(t.dark ? t.fg : t.column, t.dark ? 0.18 : 0.6)))
      .child(body)
      .when(!wide, (el) => el.child(handle));
  }
}
