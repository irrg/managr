// Today: the day's events from every calendar, in order, with the one on now
// lit and past ones faded. A Sidestep widget, written like a herdr mod.
import { View, div } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, events } from "sidestep";
import { today, rows, next, until } from "./day.js";

export default class Today extends View {
  init(_props, cx) {
    this.events = null;
    this.error = null;
    this.read(cx);
    // Times move on; calendars change rarely. Once a minute does both.
    cx.timer.every(60_000, (cx) => this.read(cx));
  }

  read(cx) {
    cx.spawn(async (cx) => {
      try {
        const { from, to } = today();
        this.events = await events(from, to);
        this.error = null;
      } catch (e) {
        this.error = String(e.message ?? e);
      }
      cx.notify();
    });
  }

  row(e, t) {
    const faded = e.when === "past";
    return h_flex()
      .px(12)
      .py(4)
      .gap(10)
      .items_start()
      .when(e.when === "now", (el) => el.bg(t.border).rounded(6).mx(4).px(8))
      .child(div().w(56).flex_none().text_size(12).text_color(faded ? t.dim : t.muted).child(e.time))
      .child(div().w(3).h(14).mt(2).rounded(2).flex_none().bg(e.color || t.dim).opacity(faded ? 0.4 : 1))
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().text_size(13).truncate().text_color(faded ? t.dim : t.fg).child(e.title || "Untitled"))
          .when(Boolean(e.location) && !faded, (el) => el.child(div().text_size(11).truncate().text_color(t.dim).child(e.location))),
      );
  }

  render() {
    const t = theme();
    if (this.error) return div().px(12).py(10).text_size(12).text_color(t.dim).child(this.error);
    if (!this.events) return div().h(40);
    const now = Date.now() / 1000;
    const list = rows(this.events, now);
    const coming = next(this.events, now);
    const soon = coming && until(coming.start, now);
    return v_flex()
      .py(4)
      .gap(2)
      .when(list.length === 0, (el) => el.child(div().px(12).py(6).text_size(13).text_color(t.muted).child("Nothing today")))
      .children(list.map((e) => this.row(e, t)))
      .when(Boolean(soon), (el) =>
        el.child(div().px(12).pt(6).text_size(11).text_color(t.dim).child(`Next: ${coming.title || "Untitled"} ${soon}`)),
      );
  }
}
