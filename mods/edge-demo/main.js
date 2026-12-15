// Edge demo (throwaway): proves a surface can be all JS. Managr gives the
// window (clear, over other windows, on every space) and the facts and
// verbs; this mod places itself on the main screen's left edge, draws a
// mostly opaque panel, resizes when its inner edge is dragged, and lists the
// spaces (click to switch) and the running apps (icons, a dot, Dock
// badges; click to switch, right-click for a menu).
// Open it with: open --env MANAGR_SURFACES=edge-demo /Applications/Managr.app
import { View, div, image } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, screens, pointer, setFrame, apps, dockBadges, activateApp, settings, setSetting, openSurface, spaces, switchSpace, managed, setManaged } from "managr";
import { edgeFrame, dragWidth, withAlpha, withBadges, menuFrame } from "./edge.js";

// The spaces, for drawing: index, name, whether current (null-safe when
// the window engine isn't running).
function spaceList() {
  return (spaces() ?? []).map((s) => ({ index: s.index, name: s.name, active: s.is_active }));
}

export default class EdgeDemo extends View {
  init(_props, cx) {
    this.width = settings().width;
    this.drag = null;
    this.placedFor = "";
    this.badges = [];
    this.apps = JSON.stringify(apps());
    this.spaces = JSON.stringify(spaceList());
    this.turnedOn = false;
    this.manage();
    this.place();
    this.readBadges(cx);
    // Each second: the screens (a resolution, the Dock) and the running apps.
    cx.timer.every(1000, (cx) => {
      const now = JSON.stringify(apps());
      const sp = JSON.stringify(spaceList());
      this.manage();
      const moved = this.place();
      if (moved || now !== this.apps || sp !== this.spaces) {
        this.apps = now;
        this.spaces = sp;
        cx.notify();
      }
    });
    cx.timer.every(3000, (cx) => this.readBadges(cx));
  }

  // Showing spaces means using them, and switching does nothing visible
  // while Rift isn't managing windows: turn that on (as ⌥Z would), once,
  // when Rift first reports spaces. ⌥Z can still turn it off after.
  manage() {
    if (this.turnedOn || spaceList().length === 0) return;
    this.turnedOn = true;
    if (!managed()) setManaged(true);
  }

  readBadges(cx) {
    cx.spawn(async (cx) => {
      try {
        this.badges = await dockBadges();
      } catch {
        this.badges = [];
      }
      cx.notify();
    });
  }

  // One space: its number on a tile, filled when it's the current one.
  space(s, t) {
    return div()
      .id(`space-${s.index}`)
      .size(28)
      .flex()
      .items_center()
      .justify_center()
      .rounded(7)
      .when(s.active, (el) => el.bg(t.tile))
      .hover((st) => st.bg(t.tile))
      .text_size(12)
      .font_weight(600)
      .text_color(s.active ? t.fg : t.muted)
      .on_click((_e, cx) => {
        cx.stop_propagation();
        switchSpace(s.index);
      })
      .child(String(s.index + 1));
  }

  // One app: its icon, a dot (brighter in front), the Dock's badge.
  app(a, t) {
    return div()
      .id(`app-${a.bundle}`)
      .relative()
      .size(40)
      .flex_none()
      .on_click((_e, cx) => {
        cx.stop_propagation();
        activateApp(a.bundle);
      })
      // Right-click: the menu, a pop-up surface beside the icon.
      .on_mouse_down("right", (e, cx) => {
        cx.stop_propagation();
        if (!e.bounds || !this.frame) return;
        const anchor = { x: this.frame.x + e.bounds.x, y: this.frame.y + e.bounds.y, width: e.bounds.width, height: e.bounds.height };
        // The menu's Show, Hide and Quit, and a move to each other space.
        const others = (spaces() ?? []).filter((s) => !s.is_active).length;
        const frame = menuFrame(anchor, 3 + others);
        openSurface("edge-menu", { frame, key: "edge-menu", props: { bundle: a.bundle, name: a.name, hidden: a.hidden, frame } });
      })
      .child(image(a.icon).size(40))
      .child(div().absolute().bottom(-5).left(18).size(4).rounded(2).bg(a.active ? t.fg : t.dim))
      .when(Boolean(a.badge), (el) =>
        el.child(
          div()
            .absolute()
            .top(-2)
            .right(-2)
            .min_w(16)
            .h(16)
            .px(4)
            .rounded(8)
            .bg(t.alert)
            .flex()
            .items_center()
            .justify_center()
            .text_size(10)
            .font_weight(700)
            .text_color(t.column)
            .child(a.badge),
        ),
      );
  }

  // Sets the window's frame when the screen or width changed. True if it did.
  place() {
    const main = screens().find((s) => s.main);
    if (!main) return false;
    const frame = edgeFrame(main.visible, this.width);
    const key = JSON.stringify(frame);
    if (key === this.placedFor) return false;
    this.placedFor = key;
    this.frame = frame;
    setFrame(frame);
    return true;
  }

  render() {
    const t = theme();
    const p = props();
    // The inner edge: press, then follow the pointer anywhere on screen.
    const handle = div()
      .id("resize")
      .absolute()
      .top(0)
      .right(0)
      .w(6)
      .h_full()
      .hover((s) => s.bg(withAlpha(t.fg, 0.12)))
      .on_mouse_down("left", (_e, cx) => {
        cx.stop_propagation();
        this.drag = { x: pointer().x, width: this.width };
      });
    return div()
      .id("edge-demo")
      .relative()
      .size_full()
      // A mostly opaque fill, a hairline on the inner edge and a highlight
      // along the top, all drawn by the mod.
      .bg(withAlpha(t.rail, 0.9))
      .border_r(1)
      .border_color(withAlpha(t.fg, 0.15))
      .on_window_mouse_move((_e, cx) => {
        if (!this.drag) return;
        const width = dragWidth(this.drag, pointer().x);
        if (width !== this.width) {
          this.width = width;
          this.place();
          cx.notify();
        }
      })
      .on_window_mouse_up("left", (_e, cx) => {
        if (this.drag && this.drag.width !== this.width) setSetting("width", this.width);
        this.drag = null;
        cx.notify();
      })
      .child(div().absolute().top(0).left(0).w_full().h(1).bg(withAlpha(t.dark ? t.fg : t.column, t.dark ? 0.18 : 0.6)))
      .child(
        v_flex()
          .size_full()
          .items_center()
          .pt(12)
          .gap(10)
          .child(div().text_size(11).text_color(t.muted).child(`${Math.round(p.width)}`))
          .children(JSON.parse(this.spaces).map((s) => this.space(s, t)))
          .children(withBadges(JSON.parse(this.apps), this.badges).map((a) => this.app(a, t))),
      )
      .child(handle);
  }
}
