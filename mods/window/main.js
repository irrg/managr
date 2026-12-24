// Window: a picture of an app's only window, for apps without a widget of
// their own. The popover says which window (props().window); the picture
// is taken
// each time the popover opens, never in the background.
import { View, div, image } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, windowImage } from "managr";
import { typeset } from "managr/ui";
import { fit } from "./fit.js";

// The tallest a preview may be, and how tall its place is before the
// picture comes (its width is the card's: props().width).
const HEIGHT = 200;
const WAITING = 120;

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
        this.shot = { id, ...(await windowImage(id, (props().width ?? 252) * 2)) };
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
    // Which window: the popover's.
    const target = props().window;
    if (!target) return div();
    // Another window gets a fresh picture (each popover is a new copy of
    // this mod, so each opening does too); plain redraws don't.
    const key = String(target.id);
    if (!this.taking && this.takenFor !== key) {
      this.takenFor = key;
      this.take(target.id, cx);
    }
    const shot = this.shot && this.shot.id === target.id ? this.shot : null;
    const width = props().width ?? 252;
    const size = shot ? fit(shot.width / 2, shot.height / 2, width, HEIGHT) : null;
    const c = t.component;
    return v_flex()
      .items_center()
      .font_family(t.font)
      .child(
        shot
          ? image(shot.path).w(size.width).h(size.height).rounded(t.radius.md).border(c.line.width).border_color(t.border)
          : div()
              .w(width)
              .h(WAITING)
              .rounded(t.radius.md)
              .bg(t.hover)
              .flex()
              .items_center()
              .justify_center()
              .child(typeset(div(), t.type.footnote).px(c.row.paddingX).text_color(t.dim).child(this.error ? this.error : "")),
      );
  }
}
