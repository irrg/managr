// Window: a picture of an app's only window, for apps without a widget of
// their own. The popover says which window (props().window, or
// popoverWindow() in the Rust rail's); the picture is taken
// each time the popover opens, never in the background.
import { View, div, image } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, popoverWindow, windowImage } from "managr";
import { fit } from "./fit.js";

// The popover's inner width, and the tallest a preview may be.
const WIDTH = 276;
const HEIGHT = 200;

export default class WindowPreview extends View {
  init(_props, _cx) {
    this.shot = null;
    this.error = null;
    this.taking = false;
    this.takenFor = null;
  }

  take(id, cx) {
    if (this.taking) return;
    this.taking = true;
    cx.spawn(async (cx) => {
      try {
        // Retina: twice the drawn width.
        this.shot = { id, ...(await windowImage(id, WIDTH * 2)) };
        this.error = null;
      } catch (e) {
        this.error = String(e.message ?? e);
      }
      this.taking = false;
      cx.notify();
    });
  }

  render(cx) {
    const t = theme();
    // Which window: a popover container's props, else the Rust rail's.
    const target = props().window ?? popoverWindow();
    if (!target) return div();
    // A new opening (or another window) gets a fresh picture; plain redraws
    // don't.
    const key = `${target.opened}:${target.id}`;
    if (!this.taking && this.takenFor !== key) {
      this.takenFor = key;
      this.take(target.id, cx);
    }
    const shot = this.shot && this.shot.id === target.id ? this.shot : null;
    const size = shot ? fit(shot.width / 2, shot.height / 2, WIDTH, HEIGHT) : null;
    return v_flex()
      .px(12)
      .pt(4)
      .pb(8)
      .gap(6)
      .items_center()
      .child(
        shot
          ? image(shot.path).w(size.width).h(size.height).rounded(6).border(1).border_color(t.border)
          : div().w(WIDTH).h(120).rounded(6).bg(t.border).opacity(0.4)
            .flex().items_center().justify_center()
            .child(div().px(16).text_size(12).text_color(t.dim).child(this.error ? this.error : "")),
      );
  }
}
