// Tag: a name (and a hint, like a shortcut) beside what the pointer rests
// on, as a pop-up surface. Whoever opens it passes `title`, `hint`, the
// `anchor` it names (in screen points) and `side` (the rail's edge, so it
// sits toward the screen's middle); it closes once the pointer leaves the
// anchor.
import { View, div } from "gpui-kit";
import { h_flex } from "gpui-base";
import { theme, props, pointer, closeWindow } from "managr";
import { typeset } from "managr/ui";

const GRACE = 100;

export default class Tag extends View {
  init(_props, cx) {
    this.away = 0;
    cx.timer.every(50, () => {
      const a = props().anchor;
      const p = pointer();
      const over = a && p.x >= a.x && p.x <= a.x + a.width && p.y >= a.y && p.y <= a.y + a.height;
      if (over) this.away = 0;
      else if ((this.away += 50) >= GRACE) closeWindow();
    });
  }

  render() {
    const t = theme();
    const c = t.component;
    const p = props();
    return div()
      .w(p.width ?? c.menu.width)
      .flex()
      .font_family(t.font)
      .when(p.side === "right", (el) => el.justify_end())
      .child(
        h_flex()
          .min_h(c.row.height)
          .gap(c.row.gap)
          .px(c.row.paddingX)
          .rounded(c.menu.radius)
          .bg(t.surface)
          .border(c.line.width)
          .border_color(t.border)
          .child(typeset(div(), t.type.headline).text_color(t.fg).child(p.title ?? ""))
          .when(Boolean(p.hint), (el) => el.child(typeset(div(), t.type.footnote).text_color(t.muted).child(p.hint ?? ""))),
      );
  }
}
