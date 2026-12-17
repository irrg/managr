// Drag ghost: what follows the pointer while an app is dragged in the
// rail: its icon, and "Remove" once a pinned app is out of the rail (the
// apps mod shares that as `app-drag`). It closes when the button is let go.
import { View, div, image } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, pointer, setFrame, closeWindow, shared } from "managr";

export default class DragGhost extends View {
  init(_props, cx) {
    this.out = false;
    cx.timer.every(16, (cx) => {
      const p = pointer();
      if (!p.buttons) return closeWindow();
      const size = props().iconSize ?? 40;
      // Moved only when the pointer has.
      if (p.x !== this.x || p.y !== this.y) {
        this.x = p.x;
        this.y = p.y;
        setFrame({ x: p.x - size / 2, y: p.y - size / 2, width: Math.max(size, 80), height: size + 24 });
      }
      const out = Boolean(shared("app-drag")?.out);
      if (out !== this.out) {
        this.out = out;
        cx.notify();
      }
    });
  }

  render() {
    const t = theme();
    const p = props();
    const size = p.iconSize ?? 40;
    return v_flex()
      .w(Math.max(size, 80))
      .items_start()
      .gap(4)
      .child(image(p.icon).size(size).opacity(0.85))
      .when(this.out, (el) =>
        el.child(div().px(6).py(1).rounded(6).bg(t.alert).text_size(11).font_weight(600).text_color(t.column).child("Remove")),
      );
  }
}
