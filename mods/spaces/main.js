// Spaces: each space as an icon-sized tile showing its icon (from the
// windows mod's `spaces`: a Lucide name, or any text; else its number), the
// current one's icon-shaped backdrop filled; click one to switch, rest on
// one for its name and shortcut, swipe two fingers across them for the next
// or previous space. Drawn inside a container (the rail), at
// `props().icon` (the icon size): a column on a side, a row on the bottom
// or when `wide`. Given a `size` along the rail, it shows what fits and
// slides to keep the current space in view (it never scrolls by hand).
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, props, spaces, switchSpace, managed, setManaged, settings, hasIcon, openSurface } from "managr";
import { Swipe, target, visibleFrom, spaceTag, tagFrame, TAG_WIDTH } from "./swipe.js";

// How long the pointer rests on a space before its tag shows.
const HOVER = 150;
// Spaces side by side in the wide rail's row.
const WIDE_FIT = 4;

// The spaces, for drawing: index, name, whether current (empty while the
// window engine isn't running).
function spaceList() {
  return (spaces() ?? []).map((s) => ({ index: s.index, name: s.name, active: s.is_active }));
}

export default class Spaces extends View {
  init(_props, cx) {
    this.turnedOn = false;
    this.swipe = new Swipe();
    this.first = 0;
    this.pending = null;
    this.spaces = JSON.stringify(spaceList());
    this.manage();
    cx.timer.every(250, (cx) => {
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

  // Resting on a space: its tag, after a moment, while the pointer stays.
  hover(s, bounds, cx) {
    const frame = props().frame;
    if (!bounds || !frame || this.pending === s.index) return;
    this.pending = s.index;
    const anchor = { x: frame.x + bounds.x, y: frame.y + bounds.y, width: bounds.width, height: bounds.height };
    cx.timer.after(HOVER, () => {
      if (this.pending !== s.index) return;
      const tag = spaceTag(s.index, settings("windows").spaces ?? [], s.name);
      const at = tagFrame(anchor, props().side);
      // As tall as it draws: centered beside a side rail, growing up
      // above a bottom one.
      const fit = props().side === "bottom" ? "end" : "center";
      openSurface("tag", { frame: at, key: "popover", fit, props: { ...tag, anchor, side: props().side, width: TAG_WIDTH } });
    });
  }

  // Two fingers across the spaces: the next or previous one. The
  // highlight moves with the fingers, like a slider.
  scrolled(e) {
    const across = props().side === "bottom" || props().wide;
    const phase = e.touch_phase === "started" ? "started" : e.touch_phase === "ended" ? "ended" : "moved";
    const step = this.swipe.feed(across ? e.delta.x : 0, across ? 0 : e.delta.y, phase);
    if (step === null) return;
    const list = spaceList();
    const active = Math.max(0, list.findIndex((s) => s.active));
    const to = target(active, -step, list.length);
    if (to !== null) switchSpace(list[to].index);
  }

  space(s, t, size, mark, cx) {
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
      .on_mouse_move((e, cx) => this.hover(s, e.bounds, cx))
      .on_hover((h) => {
        if (!h && this.pending === s.index) this.pending = null;
      })
      .on_click((_e, cx) => {
        cx.stop_propagation();
        this.pending = null;
        switchSpace(s.index);
      })
      .child(face);
  }

  render(cx) {
    const t = theme();
    const p = props();
    const size = p.icon ?? 40;
    const gap = Math.round(size / 20);
    const pitch = size + gap;
    const marks = (settings("windows").spaces ?? []).map((s) => s.icon);
    const list = JSON.parse(this.spaces);
    const across = p.side === "bottom" || Boolean(p.wide);
    // What fits: a sized section, or the wide rail's row; else all of them.
    const fit = p.wide ? WIDE_FIT : typeof p.size === "number" ? Math.max(1, Math.floor(p.size / pitch)) : list.length;
    const active = Math.max(0, list.findIndex((s) => s.active));
    this.first = visibleFrom(Math.min(this.first, Math.max(0, list.length - fit)), active, fit);
    const shift = this.first * pitch;
    const row = (across ? h_flex() : v_flex())
      .items_center()
      .gap(gap)
      .children(list.map((s) => this.space(s, t, size, marks[s.index], cx)));
    // Clipped to what fits, slid to keep the current space in view.
    // On the bottom, the rail's height; wide, a row across the rail with
    // room either side.
    const box = p.side === "bottom" ? h_flex().h_full() : p.wide ? h_flex().px(Math.round((p.width - 4 * pitch) / 8)) : v_flex().w_full();
    return box
      .id("spaces")
      .items_center()
      .overflow_hidden()
      .when(fit < list.length, (el) => (across ? el.w(fit * pitch - gap) : el.h(fit * pitch - gap)))
      .on_scroll_wheel((e) => this.scrolled(e))
      .child(across ? row.ml(-shift) : row.mt(-shift));
  }
}
