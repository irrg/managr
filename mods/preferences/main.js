// Preferences: the gear at the rail's end. Its card is a small menu, the
// same as Managr's menu bar item: Preferences…, the mods that open as
// tiles, Quit Managr. A click opens the card at once (the rail does that:
// the gear doesn't take the click itself).
//
// Signals that belong to no app (sent to Managr's bus without an `app`)
// show here too: a red dot on the gear, drawn like the Trash's dot, and the
// signals at the top of the card. Nothing on the rail moves for them.
import { View, div, svg } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, openPreferences, tiles, openTile, quit, signals, openSignal, dismissSignal, closeWindow, share } from "managr";
import { orphans, fingerprint } from "./orphans.js";

export default class Preferences extends View {
  init(_props, cx) {
    this.orphans = orphans(signals());
    this.seen = fingerprint(this.orphans);
    // The bus is in-process, so checking each second costs next to nothing.
    cx.timer.every(1000, (cx) => {
      const list = orphans(signals());
      const now = fingerprint(list);
      if (now !== this.seen) {
        this.orphans = list;
        this.seen = now;
        cx.notify();
      }
    });
  }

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
      // Done with the card: it closes (and its item stops being lit).
      .on_click(() => {
        action();
        share("lit", null);
        closeWindow();
      })
      .child(label);
  }

  line(t) {
    return div().h(1).mx(12).my(4).bg(t.border);
  }

  // One signal: its title (red when urgent) and detail; a click runs its
  // first action, × hides it until it's sent again.
  signalRow(s, t) {
    const key = `${s.source}-${s.id}`;
    return div()
      .id(`signal-${key}`)
      .px(12)
      .py(4)
      .mx(4)
      .rounded(6)
      .flex()
      .items_center()
      .gap(8)
      .hover((st) => st.bg(t.border))
      .on_click(() => openSignal(s.source, s.id))
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().text_size(13).truncate().text_color(s.urgency === "high" ? t.alert : t.fg).child(s.title))
          .when(Boolean(s.detail), (el) => el.child(div().text_size(11).truncate().text_color(t.dim).child(s.detail))),
      )
      .child(
        div()
          .id(`dismiss-${key}`)
          .px(4)
          .text_size(13)
          .text_color(t.dim)
          .hover((st) => st.text_color(t.fg))
          .on_click((_e, cx) => {
            cx.stop_propagation();
            dismissSignal(s.source, s.id);
            this.orphans = this.orphans.filter((o) => o !== s);
            this.seen = fingerprint(this.orphans);
            cx.notify();
          })
          .child("×"),
      );
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") {
      // Sized from the rail's icon size (40 is standard).
      const k = p.height / 40;
      return div()
        .id("preferences")
        .w(p.width)
        .h(p.height)
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .child(svg("icons/settings.svg").size(Math.round(16 * k)).text_color(t.muted))
        // Something wants you that belongs to no app: the Trash's dot, in red.
        .when(this.orphans.length > 0, (el) => el.child(div().absolute().top(9 * k).right(10 * k).size(5).rounded(3).bg(t.alert)));
    }
    const list = tiles();
    return v_flex()
      .py(2)
      .when(this.orphans.length > 0, (el) =>
        el.children(this.orphans.map((s) => this.signalRow(s, t))).child(this.line(t)),
      )
      .child(this.row("open-preferences", "Preferences…", t, () => openPreferences()))
      .when(list.length > 0, (el) =>
        el.child(this.line(t)).children(list.map((m) => this.row(`tile-${m.name}`, `Open ${m.title}`, t, () => openTile(m.name)))),
      )
      .child(this.line(t))
      .child(this.row("quit", "Quit Managr", t, () => quit()));
  }
}
