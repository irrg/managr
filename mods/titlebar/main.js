// Title bar: a tile's title strip, as a mod. The tile's title (from props),
// dragged to move the window, and a close button on the left, as macOS
// puts it. A stack puts it first.
import { View, div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { theme, props, closeWindow, moveWindow } from "managr";

export default class TitleBar extends View {
  render() {
    const t = theme();
    const p = props();
    return h_flex()
      .w(p.width)
      .h(28)
      .pl(4)
      .pr(12)
      .gap(8)
      .items_center()
      .border_b(1)
      .border_color(t.border)
      .child(
        div()
          .id("titlebar-close")
          .size(24)
          .rounded(6)
          .flex()
          .items_center()
          .justify_center()
          .hover((s) => s.bg(t.border))
          .on_click(() => closeWindow())
          .child(svg("icons/x.svg").size(14).text_color(t.muted)),
      )
      .child(
        // Everything but the close button moves the window.
        div()
          .id("titlebar-drag")
          .flex_1()
          .h_full()
          .flex()
          .items_center()
          .text_size(11)
          .font_weight(600)
          .text_color(t.muted)
          .on_mouse_down("left", () => moveWindow())
          .child(p.title ?? ""),
      );
  }
}
