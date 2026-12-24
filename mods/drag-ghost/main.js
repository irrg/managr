// Drag ghost: what follows the pointer while an app is dragged in the
// rail: its icon, and "Remove" once a pinned app is out of the rail (the
// apps mod shares that as `app-drag`). It closes when the button is let go.
import { View, image } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { typeset } from "managr/ui";
import { theme, props, pointer, setFrame, closeWindow, shared } from "managr";
import { ghostFrame } from "./ghost.js";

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
        setFrame(ghostFrame(p, size));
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
    const c = t.component;
    const p = props();
    const size = p.iconSize ?? 40;
    return v_flex()
      .min_w(size)
      .items_start()
      .gap(t.space["2"])
      .font_family(t.font)
      // literal: the dragged icon is see-through, as the Dock's is
      .child(image(p.icon).size(size).opacity(0.85))
      // Out of the rail, a kept app would leave it: said as a destructive
      // button says it, danger text on a quiet button's fill.
      .when(this.out, (el) =>
        el.child(
          typeset(h_flex().items_center().min_h(c.button.height).px(c.button.paddingX).rounded(c.button.radius).bg(t.control), t.type.label)
            .text_color(t.danger)
            .child("Remove"),
        ),
      );
  }
}
