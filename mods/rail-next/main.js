// Rail (next): the Rail as a container mod, to become `rail` when the
// Rust Rail retires. A surface, all JS. Managr gives the
// window (clear, over other windows, on every space) and the facts and
// verbs; this mod places itself on the main screen's left edge, draws a
// mostly opaque panel, resizes when its inner edge is dragged, and shows
// the mods its `items` setting lists, top to bottom (spaces and apps
// by default). It draws nothing of theirs.
// Open it with: open --env MANAGR_SURFACES=rail-next /Applications/Managr.app
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { theme, screens, pointer, setFrame, settings, setSetting } from "managr";
import { edgeFrame, dragWidth, withAlpha, children } from "./rail.js";

export default class RailNext extends View {
  init(_props, cx) {
    this.width = settings().width;
    this.drag = null;
    this.placedFor = "";
    this.frame = null;
    this.place();
    // Each second: the screens (a resolution, the Dock).
    cx.timer.every(1000, (cx) => {
      if (this.place()) cx.notify();
    });
  }

  // Sets the window's frame when the screen or width changed. True if it did.
  place() {
    const main = screens().find((s) => s.main);
    if (!main) return false;
    const frame = edgeFrame(main.visible, this.width);
    const key = JSON.stringify(frame);
    if (key === this.placedFor) return false;
    this.placedFor = key;
    this.frame = frame;
    setFrame(frame);
    return true;
  }

  render() {
    const t = theme();
    const items = children(settings().items, this.frame, this.width, "left");
    // The inner edge: press, then follow the pointer anywhere on screen.
    const handle = div()
      .id("resize")
      .absolute()
      .top(0)
      .right(0)
      .w(6)
      .h_full()
      .hover((s) => s.bg(withAlpha(t.fg, 0.12)))
      .on_mouse_down("left", (_e, cx) => {
        cx.stop_propagation();
        this.drag = { x: pointer().x, width: this.width };
      });
    return div()
      .id("rail-next")
      .relative()
      .size_full()
      // A mostly opaque fill, a hairline on the inner edge and a highlight
      // along the top, all drawn by the mod.
      .bg(withAlpha(t.rail, 0.9))
      .border_r(1)
      .border_color(withAlpha(t.fg, 0.15))
      .on_window_mouse_move((_e, cx) => {
        if (!this.drag) return;
        const width = dragWidth(this.drag, pointer().x);
        if (width !== this.width) {
          this.width = width;
          this.place();
          cx.notify();
        }
      })
      .on_window_mouse_up("left", (_e, cx) => {
        if (this.drag && this.drag.width !== this.width) setSetting("width", this.width);
        this.drag = null;
        cx.notify();
      })
      .child(div().absolute().top(0).left(0).w_full().h(1).bg(withAlpha(t.dark ? t.fg : t.column, t.dark ? 0.18 : 0.6)))
      .child(
        // Scrolls when what it holds is taller than the screen.
        v_flex()
          .id("items")
          .size_full()
          .overflow_y_scroll()
          .items_center()
          .pt(12)
          .pb(12)
          .gap(10)
          .children(
            items.map((c) =>
              c.line
                ? div().w(this.width - 20).h(1).flex_none().bg(withAlpha(t.fg, 0.15))
                : Mod(c.mod, c.key, JSON.stringify(c.props)).w_full().flex_none(),
            ),
          ),
      )
      .child(handle);
  }
}
