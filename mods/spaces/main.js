// Spaces: each space as an icon-sized tile showing its icon (from the
// windows mod's `spaces`: a Lucide name, or any text; else its number), the
// current one's icon-shaped backdrop filled; click one to switch. Drawn
// inside a container (rail-next), at `props().icon` (the icon size).
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, props, spaces, switchSpace, managed, setManaged, settings, hasIcon } from "managr";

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

  space(s, t, size, mark) {
    const color = s.active ? t.fg : t.muted;
    const face = mark && hasIcon(mark)
      ? svg(`icons/${mark}.svg`).size(Math.round(size * 0.4)).text_color(color)
      : div().child(mark || String(s.index + 1));
    return div()
      .id(`space-${s.index}`)
      .relative()
      .size(size)
      .flex_none()
      .flex()
      .items_center()
      .justify_center()
      .text_size(12)
      .font_weight(600)
      .text_color(color)
      // The app icon's shape behind it: filled for the current space, lit
      // on hover.
      .child(
        div()
          .absolute()
          .top(size * 0.1)
          .left(size * 0.1)
          .size(size * 0.8)
          .rounded(size * 0.175)
          .when(s.active, (el) => el.bg(t.tile))
          .hover((st) => st.bg(t.tile)),
      )
      .on_click((_e, cx) => {
        cx.stop_propagation();
        switchSpace(s.index);
      })
      .child(face);
  }

  render() {
    const t = theme();
    // A row on the bottom rail, a column on the sides.
    const size = props().icon ?? 40;
    const marks = (settings("windows").spaces ?? []).map((s) => s.icon);
    const box = props().side === "bottom" ? h_flex().h_full() : v_flex().w_full();
    // Spaced as the apps are (2 at 40 pt).
    return box
      .items_center()
      .gap(Math.round(size / 20))
      .children(JSON.parse(this.spaces).map((s) => this.space(s, t, size, marks[s.index])));
  }
}
