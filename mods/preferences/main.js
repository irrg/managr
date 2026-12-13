// Preferences: the gear at the rail's end. Its card is a small menu, the
// same as Sidestep's menu bar item: Preferences…, the mods that open as
// tiles, Quit Sidestep. A click opens the card at once (the rail does that:
// the gear doesn't take the click itself).
import { View, div, svg } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, openPreferences, tiles, openTile, quit } from "sidestep";

export default class Preferences extends View {
  row(id, label, t, action) {
    return div()
      .id(id)
      .h(28)
      .px(12)
      .mx(4)
      .rounded(6)
      .flex()
      .items_center()
      .text_size(13)
      .text_color(t.fg)
      .hover((s) => s.bg(t.border))
      .on_click(() => action())
      .child(label);
  }

  line(t) {
    return div().h(1).mx(12).my(4).bg(t.border);
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") {
      return div()
        .id("preferences")
        .w(p.width)
        .h(p.height)
        .flex()
        .items_center()
        .justify_center()
        .child(svg("icons/settings.svg").size(16).text_color(t.muted));
    }
    const list = tiles();
    return v_flex()
      .py(2)
      .child(this.row("open-preferences", "Preferences…", t, () => openPreferences()))
      .when(list.length > 0, (el) =>
        el.child(this.line(t)).children(list.map((m) => this.row(`tile-${m.name}`, `Open ${m.title}`, t, () => openTile(m.name)))),
      )
      .child(this.line(t))
      .child(this.row("quit", "Quit Sidestep", t, () => quit()));
  }
}
