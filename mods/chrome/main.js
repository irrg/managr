// Chrome: a tile's title strip, as a plugin. The tile's title (from props),
// dragged to move the window, and a close button. A stack puts it first.
import { View, div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { theme, props, closeWindow, moveWindow } from "sidestep";

export default class Chrome extends View {
  render() {
    const t = theme();
    const p = props();
    return h_flex()
      .w(p.width)
      .h(28)
      .pl(12)
      .pr(4)
      .gap(8)
      .items_center()
      .border_b(1)
      .border_color(t.border)
      .child(
        // Everything but the close button moves the window.
        div()
          .id("chrome-drag")
          .flex_1()
          .h_full()
          .flex()
          .items_center()
          .text_size(11)
          .font_weight(600)
          .text_color(t.muted)
          .on_mouse_down("left", () => moveWindow())
          .child(p.title ?? ""),
      )
      .child(
        div()
          .id("chrome-close")
          .size(24)
          .rounded(6)
          .flex()
          .items_center()
          .justify_center()
          .hover((s) => s.bg(t.border))
          .on_click(() => closeWindow())
          .child(svg("icons/x.svg").size(14).text_color(t.muted)),
      );
  }
}
