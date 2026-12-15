// Spaces: the spaces as numbered tiles, the current one
// filled; click one to switch. Drawn inside a container (rail-next), to
// `props().width`.
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, spaces, switchSpace, managed, setManaged } from "managr";

// The spaces, for drawing: index, name, whether current (empty while the
// window engine isn't running).
function spaceList() {
  return (spaces() ?? []).map((s) => ({ index: s.index, name: s.name, active: s.is_active }));
}

export default class Spaces extends View {
  init(_props, cx) {
    this.turnedOn = false;
    this.spaces = JSON.stringify(spaceList());
    this.manage();
    cx.timer.every(1000, (cx) => {
      this.manage();
      const now = JSON.stringify(spaceList());
      if (now !== this.spaces) {
        this.spaces = now;
        cx.notify();
      }
    });
  }

  // Showing spaces means using them, and switching does nothing visible
  // while Rift isn't managing windows: turn that on (as ⌥Z would), once,
  // when Rift first reports spaces. ⌥Z can still turn it off after.
  manage() {
    if (this.turnedOn || spaceList().length === 0) return;
    this.turnedOn = true;
    if (!managed()) setManaged(true);
  }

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

  render() {
    const t = theme();
    return v_flex().w_full().items_center().gap(10).children(JSON.parse(this.spaces).map((s) => this.space(s, t)));
  }
}
