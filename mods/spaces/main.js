// Spaces: each space as an icon-sized tile showing its icon (from the
// windows mod's `spaces`: a Lucide name, or any text; else its number), the
// current one's icon-shaped backdrop filled; click one to switch, rest on
// one for its name and shortcut, swipe two fingers across them for the next
// or previous space. Drawn inside a container (the rail), at
// `props().icon` (the icon size): a column on a side, a row on the bottom,
// rows of four when `wide`; with `props().small` "wrap", two across the
// rail (columns of two on the bottom, rows of two on a side). Always every space: it never clips or scrolls.
// It's also the spaces provider ("provides": "spaces"): it shares the
// space shown under `spaces.current` (current.js), so the rail's "here"
// apps are that space's, and does what others ask through
// request("spaces", …): switch, moveWindow, focus.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, props, spaces, switchSpace, moveWindowToSpace, focusWindow, managed, setManaged, settings, hasIcon, openSurface, share, nextRequest, provider } from "managr";
import { Swipe, target, spaceTag, tagFrame, TAG_WIDTH } from "./swipe.js";
import { inPairs } from "./layout.js";
import { current, shouldShare, steps, SPACE_KEY } from "./current.js";

// How long the pointer rests on a space before its tag shows.
const HOVER = 150;
// Spaces side by side in the wide rail's row.
const WIDE_FIT = 4;

// The spaces, for drawing: index, name, whether current (empty while the
// window engine isn't running).
// Only while it's the spaces provider: the engine's calls are refused
// otherwise.
const providing = () => provider("spaces") === "spaces";

function spaceList() {
  if (!providing()) return [];
  return (spaces() ?? []).map((s) => ({ index: s.index, name: s.name, active: s.is_active }));
}

export default class Spaces extends View {
  init(_props, cx) {
    this.turnedOn = false;
    this.swipe = new Swipe();
    this.pending = null;
    this.spaces = JSON.stringify(spaceList());
    this.manage();
    // The space shown, for the rail's "here": soon after a switch, and
    // again each second while nothing changes.
    this.shared = null;
    this.provide();
    cx.timer.every(50, () => this.provide());
    // What other mods ask of the spaces.
    cx.spawn(async (cx) => {
      for (;;) {
        const r = await nextRequest();
        try {
          this.run(r);
        } catch (e) {
          console.error(`spaces: ${r.verb} from ${r.from} failed: ${e}`);
        }
        this.provide();
        cx.notify();
      }
    });
    cx.timer.every(250, (cx) => {
      this.manage();
      const now = JSON.stringify(spaceList());
      if (now !== this.spaces) {
        this.spaces = now;
        cx.notify();
      }
    });
  }

  // A request, done through the window engine.
  run(r) {
    if (!providing()) return;
    for (const step of steps(r.verb, r.args, spaces() ?? [])) {
      if (step.switch != null) switchSpace(step.switch);
      else if (step.move != null) moveWindowToSpace(step.move, step.to);
      else if (step.focus) focusWindow(step.focus);
    }
  }

  provide() {
    if (!providing()) return;
    const now = Date.now();
    const next = current(spaces() ?? [], now);
    if (!shouldShare(this.shared, next, now)) return;
    this.shared = next;
    share(SPACE_KEY, next);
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
    const spaces = list.map((s) => this.space(s, t, size, marks[s.index], cx));
    // Every space, always: the two-finger swipe switches spaces here, so
    // a clipped list could never be scrolled. A column on a side, a row on
    // the bottom; wide, rows of WIDE_FIT across the rail.
    // Wrapped: in twos across the rail, filled in reading order.
    const wrap = p.small === "wrap" && !p.wide;
    const pairs = () => inPairs(spaces);
    const box =
      wrap && p.side === "bottom"
        ? // Centered in the rail's height, as the row is.
          h_flex().h_full().items_center().gap(gap).children(pairs().map((two) => v_flex().gap(gap).children(two)))
        : wrap
          ? v_flex().w_full().items_center().gap(gap).child(v_flex().w(2 * pitch - gap).gap(gap).children(pairs().map((two) => h_flex().gap(gap).children(two))))
          : p.side === "bottom"
        ? h_flex().h_full().items_center().gap(gap).children(spaces)
        : p.wide
          ? h_flex().w_full().justify_center().child(h_flex().flex_wrap().w(WIDE_FIT * pitch - gap).gap(gap).children(spaces))
          : v_flex().w_full().items_center().gap(gap).children(spaces);
    return box.id("spaces").on_scroll_wheel((e) => this.scrolled(e));
  }
}
