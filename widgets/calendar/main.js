// Today: the day's events from every calendar, in order, with the one on now
// lit and past ones faded. A Sidestep widget, written like a herdr mod.
import { View, div } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, events, props } from "sidestep";
import { today, rows, next, until, weekday } from "./day.js";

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

  // Today's date, as Apple's Calendar icon shows it.
  date(t) {
    const d = new Date();
    return v_flex()
      .w(32)
      .flex_none()
      .items_center()
      .child(div().text_size(8).font_weight(700).text_color("#e5484d").child(weekday(d)))
      .child(div().text_size(16).font_weight(600).line_height(17).text_color(t.fg).child(String(d.getDate())));
  }

  // In the rail, in place of Calendar's icon: the date (narrow), and what's
  // next beside it (wide).
  rail(p, t) {
    if (p.size !== "tile") return div().w(p.width).h(p.height).flex().items_center().justify_center().child(this.date(t));
    const now = Date.now() / 1000;
    const coming = this.events ? next(this.events, now) : null;
    const soon = coming && until(coming.start, now);
    return h_flex()
      .w(p.width)
      .h(p.height)
      .px(4)
      .gap(5)
      .items_center()
      .child(this.date(t))
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().text_size(11).text_color(soon ? t.fg : t.dim).truncate().child(soon ?? "Free"))
          .when(Boolean(soon), (el) => el.child(div().text_size(10).text_color(t.muted).truncate().child(coming.title || "Untitled"))),
      );
  }

  // As a tile among windows: the day, at a readable size, in a centered
  // column (a list stretched across a wide window is hard to read).
  big(p, t) {
    const d = new Date();
    const heading = d.toDateString();
    const now = Date.now() / 1000;
    const list = this.events ? rows(this.events, now) : [];
    return v_flex()
      .size_full()
      .items_center()
      .pt(32)
      .child(
        v_flex()
          .w(Math.min(560, p.width - 48))
          .gap(4)
          .child(div().text_size(22).font_weight(600).text_color(t.fg).pb(12).child(heading))
          .when(Boolean(this.error), (el) => el.child(div().text_size(13).text_color(t.dim).child(this.error)))
          .when(!this.error && list.length === 0, (el) => el.child(div().text_size(15).text_color(t.muted).child("Nothing today")))
          .children(list.map((e) => this.row(e, t))),
      );
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") return this.rail(p, t);
    if (p.place === "tile") return this.big(p, t);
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
