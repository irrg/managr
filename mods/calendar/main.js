// Today: the day's events from every calendar, in order, with the one on now
// lit and past ones faded. A Managr mod.
import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, events, props } from "managr";
import { section, row, state, typeset } from "managr/ui";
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
        this.error = "Allow Managr in System Settings › Privacy & Security › Calendars.";
      }
      cx.notify();
    });
  }

  // An event: its calendar's colour as a bar, its title (and where), its
  // time; the one on now is the current row, past ones muted.
  row(e, t) {
    const c = t.component;
    const faded = e.when === "past";
    const bar = div()
      .w(t.space["1"])
      .h(c.icon.size)
      .rounded(t.radius.xs)
      .flex_none()
      .bg(faded ? t.border : e.color || t.dim);
    // In an icon's room, so the text and the line under it line up with
    // rows that have icons.
    return row(e.title || "Untitled", e.time, {
      icon: h_flex().w(c.icon.size).flex_none().justify_center().child(bar),
      subtitle: e.location && !faded ? e.location : null,
      muted: faded,
      current: e.when === "now",
    });
  }

  // Two short lines, centered as a block: a small top line over a bold one,
  // in the app icon's shape the rail gives (props().icon), on our own
  // background (theme().tile). Text scales with the icon, which is a
  // setting (`k`: 1 at the standard 32-point icon), so its sizes are a
  // calendar icon's proportions, not the type scale's.
  stack(top, topColor, main, t, icon) {
    const k = icon.size / 32;
    return v_flex()
      .size(icon.size)
      .flex_none()
      .rounded(icon.radius)
      .bg(t.tile)
      .font_family(t.font)
      .items_center()
      .justify_center()
      // literal: tight lines (a multiplier) keep the block centred; 9 pt at a 32 pt icon, as Calendar's own
      .child(div().text_size(9 * k).line_height(1.1).font_weight(t.type.headline.weight).text_color(topColor).child(top))
      // A date ("16") is big; a time ("9:30", "10:30") smaller, so it fits
      // across the icon on one line.
      // literal: tight lines (a multiplier) keep the block centred
      .child(div().text_size(mainSize(main) * k).line_height(1.1).font_weight(t.type.headline.weight).whitespace_nowrap().text_color(t.fg).child(main));
  }

  // Today's date, as Apple's Calendar icon shows it.
  date(t, icon) {
    const d = new Date();
    // Red, as Calendar's own icon has it: danger is the theme's red for text.
    return this.stack(weekday(d), t.danger, String(d.getDate()), t, icon);
  }

  // The next meeting today: how soon over its time ("25m" over "2:30").
  nextUp(coming, now, t, icon) {
    return this.stack(soon(coming.start, now), coming.color || t.danger, shortClock(coming.start), t, icon);
  }

  // In the rail, in place of Calendar's icon: the next meeting if there is
  // one today, else the date. (Without calendar access: the date.)
  rail(p, t) {
    const now = Date.now() / 1000;
    const coming = this.events ? next(this.events, now) : null;
    return div().w(p.width).h(p.height).flex().items_center().justify_center().child(coming ? this.nextUp(coming, now, t, p.icon) : this.date(t, p.icon));
  }

  // The events, in a group, and what's next as its note; or what's wrong.
  day(t) {
    if (this.error) return state({ icon: "calendar", error: true, title: "Calendars can't be read", hint: this.error });
    const now = Date.now() / 1000;
    const list = rows(this.events, now);
    const coming = next(this.events, now);
    const left = coming && until(coming.start, now);
    const note = left ? { note: `Next: ${coming.title || "Untitled"} ${left}` } : {};
    if (list.length === 0) return section(note, row("Nothing today", null, { muted: true }));
    return section(note, ...list.map((e) => this.row(e, t)));
  }

  // As a tile among windows: the day, under its date, in the window's
  // padding (its title bar is above), in a column a readable width.
  big(p, t) {
    const c = t.component;
    const heading = new Date().toDateString();
    return v_flex()
      .px(c.tile.padding)
      .pb(c.tile.padding)
      .gap(c.section.gap)
      .font_family(t.font)
      .child(typeset(div(), t.type.title).px(c.row.paddingX).text_color(t.fg).child(heading))
      .child(this.events || this.error ? this.day(t) : div().min_h(c.row.height));
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") return this.rail(p, t);
    if (p.place === "tile") return this.big(p, t);
    if (!this.events && !this.error) return div().min_h(t.component.row.tallHeight);
    return this.day(t);
  }
}
