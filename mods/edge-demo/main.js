// Edge demo (throwaway): proves a surface can be all JS. Managr gives the
// window (clear, over other windows, on every space) and the facts and
// verbs; this mod places itself on the main screen's left edge, draws a
// mostly opaque panel, and resizes when its inner edge is dragged.
// Open it with: open --env MANAGR_SURFACES=edge-demo /Applications/Managr.app
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, screens, pointer, setFrame } from "managr";
import { edgeFrame, dragWidth, withAlpha } from "./edge.js";

export default class EdgeDemo extends View {
  init(_props, cx) {
    this.width = 62;
    this.drag = null;
    this.placedFor = "";
    this.place();
    // The screens change (a resolution, the Dock): place again.
    cx.timer.every(1000, (cx) => {
      if (this.place()) cx.notify();
    });
  }

  // Sets the window's frame when the screen or width changed. True if it did.
  place() {
    const main = screens().find((s) => s.main);
    if (!main) return false;
    const frame = edgeFrame(main.visible, this.width);
    const key = JSON.stringify(frame);
    if (key === this.placedFor) return false;
    this.placedFor = key;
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
        this.drag = null;
        cx.notify();
      })
      .child(div().absolute().top(0).left(0).w_full().h(1).bg(withAlpha(t.dark ? t.fg : t.column, t.dark ? 0.18 : 0.6)))
      .child(
        v_flex()
          .size_full()
          .items_center()
          .justify_center()
          .gap(4)
          .child(div().text_size(11).text_color(t.muted).child("edge"))
          .child(div().text_size(13).font_weight(600).text_color(t.fg).child(`${Math.round(p.width)}`)),
      )
      .child(handle);
  }
}
