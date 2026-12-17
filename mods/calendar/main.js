// Today: the day's events from every calendar, in order, with the one on now
// lit and past ones faded. A Managr mod.
import { View, div } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, events, props } from "managr";
import { today, rows, next, until, weekday, shortClock, soon, mainSize } from "./day.js";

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
        // Almost always the permission; said in words, not as the raw error.
        this.error = "Calendars can't be read. Allow Managr in System Settings › Privacy & Security › Calendars.";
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

  // Two short lines, centered as a block: a small top line over a bold one.
  // Tight line heights (multipliers: a bare number here is not points), or
  // default spacing pushes the block off-center.
  // In the app icon's shape the rail gives (props().icon), on our own
  // background: theme().tile, which shows on glass in light and dark.
  // Text scales with it (`k`: 1 at the standard 32-point icon).
  stack(top, topColor, main, t, icon) {
    const k = icon.size / 32;
    return v_flex()
      .size(icon.size)
      .flex_none()
      .rounded(icon.radius)
      .bg(t.tile)
      .items_center()
      .justify_center()
      .child(div().text_size(9 * k).line_height(1.1).font_weight(700).text_color(topColor).child(top))
      // A date ("16") is big; a time ("9:30", "10:30") smaller, so it fits
      // across the icon on one line.
      .child(div().text_size(mainSize(main) * k).line_height(1.1).font_weight(600).whitespace_nowrap().text_color(t.fg).child(main));
  }

  // Today's date, as Apple's Calendar icon shows it.
  date(t, icon) {
    const d = new Date();
    return this.stack(weekday(d), t.alert, String(d.getDate()), t, icon);
  }

  // The next meeting today: how soon over its time ("25m" over "2:30").
  nextUp(coming, now, t, icon) {
    return this.stack(soon(coming.start, now), coming.color || t.alert, shortClock(coming.start), t, icon);
  }

  // In the rail, in place of Calendar's icon: the next meeting if there is
  // one today, else the date. (Without calendar access: the date.)
  rail(p, t) {
    const now = Date.now() / 1000;
    const coming = this.events ? next(this.events, now) : null;
    return div().w(p.width).h(p.height).flex().items_center().justify_center().child(coming ? this.nextUp(coming, now, t, p.icon) : this.date(t, p.icon));
  }

  // As a tile among windows: the day, at a readable size, in a centered
  // column (a list stretched across a wide window is hard to read).
  big(p, t) {
    const d = new Date();
    const heading = d.toDateString();
    const now = Date.now() / 1000;
    const list = this.events ? rows(this.events, now) : [];
    // Its natural size, padded: the tile's window fits itself to this.
    return v_flex()
      .p(24)
      .child(
        v_flex()
          .w(Math.max(160, p.width - 48))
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
    const left = coming && until(coming.start, now);
    return v_flex()
      .py(4)
      .gap(2)
      .when(list.length === 0, (el) => el.child(div().px(12).py(6).text_size(13).text_color(t.muted).child("Nothing today")))
      .children(list.map((e) => this.row(e, t)))
      .when(Boolean(left), (el) =>
        el.child(div().px(12).pt(6).text_size(11).text_color(t.dim).child(`Next: ${coming.title || "Untitled"} ${left}`)),
      );
  }
}
