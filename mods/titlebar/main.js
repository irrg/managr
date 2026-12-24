// Title bar: a tile's title strip, as a mod (docs/design/2026-12-23/
// components.md §4). On the left the close button, a circle that shows its
// x under the pointer; in the middle the mod's icon and the tile's title
// (from props); everything but the button drags the window. Dimmed while
// the window is in the background. Every tile has it first, as does a
// stack that names it.
import { View, div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { theme, props, closeWindow, moveWindow, hasIcon } from "managr";
import { typeset } from "managr/ui";

// Whether this window is in front (no window to ask, in a check or a test:
// in front).
const active = () => globalThis.window?.is_window_active?.() ?? true;

export default class TitleBar extends View {
  init(_props, cx) {
    this.hover = false;
    this.front = active();
    // The window coming forward or going back redraws the bar.
    cx.timer.every(250, (cx) => {
      const now = active();
      if (now === this.front) return;
      this.front = now;
      cx.notify();
    });
  }

  render() {
    const t = theme();
    const c = t.component;
    const p = props();
    const front = active();
    this.front = front;
    const ink = front ? t.fg : t.dim;
    // The click area is 24 square (space 12); the circle sits in it.
    const area = t.space["12"];
    const circle = this.hover ? t.solid : front ? t.input : t.border;
    const close = div()
      .id("titlebar-close")
      .size(area)
      .flex_none()
      .flex()
      .items_center()
      .justify_center()
      .on_hover((inside, cx) => {
        this.hover = inside;
        cx?.notify?.();
      })
      .on_mouse_down("left", (_e, cx) => cx.stop_propagation())
      .on_click(() => closeWindow())
      .child(
        div()
          .size(c.tile.closeSize)
          .rounded(t.radius.full)
          .bg(circle)
          .flex()
          .items_center()
          .justify_center()
          // The x, 10 across (space 5), only under the pointer.
          .when(this.hover, (el) => el.child(svg("icons/x.svg").size(t.space["5"]).text_color(t.onSolid))),
      );
    // Over a window with a sidebar (props().sidebar, its width), the
    // sidebar's fill and line run up under the bar, and the title centres
    // over the content beside it.
    const sidebar = typeof p.sidebar === "number" && p.sidebar > c.tile.padding ? p.sidebar : 0;
    return h_flex()
      .id("titlebar")
      .relative()
      .w(p.width)
      .min_h(c.tile.barHeight)
      .px(c.tile.padding)
      .items_center()
      .bg(t.surface)
      .font_family(t.font)
      // Everything but the close button moves the window.
      .on_mouse_down("left", () => moveWindow())
      .when(sidebar > 0, (el) =>
        el.child(div().absolute().top(0).bottom(0).left(0).w(sidebar).bg(t.rail).border_r(c.line.width).border_color(t.border)),
      )
      .child(sidebar > 0 ? div().w(sidebar - c.tile.padding).flex_none().flex().items_center().child(close) : close)
      .child(
        h_flex()
          .id("titlebar-drag")
          .flex_1()
          .min_w(0)
          .justify_center()
          .items_center()
          .gap(t.space["3"])
          .when(Boolean(p.icon) && hasIcon(p.icon), (el) => el.child(svg(`icons/${p.icon}.svg`).size(c.icon.tileGlyph).flex_none().text_color(ink)))
          .child(typeset(div(), t.type.headline).min_w(0).truncate().text_color(ink).child(p.title ?? "")),
      )
      // As wide as the button, so the title sits in the middle.
      .when(sidebar === 0, (el) => el.child(div().size(area).flex_none()));
  }
}
