// Trash: in the rail with no app, like the Dock's. The icon shows whether
// anything is in it; click opens it in Finder. Its card counts the items
// and empties it, asking once more first: emptying can't be undone.
// Finder is asked through AppleScript (macOS asks once to allow that):
// reading ~/.Trash directly would need Full Disk Access.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, props, settings, appleScript } from "managr";
import { describe, parseCount, interval } from "./count.js";

export default class Trash extends View {
  init(_props, cx) {
    this.count = null;
    this.confirming = false;
    this.error = null;
    this.last = 0;
    this.read(cx);
    // Checked each second against the refresh setting as it is now, so a
    // change applies without reloading.
    cx.timer.every(1000, (cx) => {
      if (Date.now() - this.last >= interval(settings().refresh)) this.read(cx);
    });
  }

  read(cx) {
    this.last = Date.now();
    cx.spawn(async (cx) => {
      try {
        this.count = parseCount(await appleScript(`tell application "Finder" to count items of trash`));
        this.error = null;
      } catch (e) {
        this.error = String(e.message ?? e);
      }
      cx.notify();
    });
  }

  open() {
    appleScript(`tell application "Finder"
  activate
  open trash
end tell`).catch(() => null);
  }

  empty(cx) {
    this.confirming = false;
    cx.spawn(async (cx) => {
      await appleScript(`tell application "Finder" to empty trash`).catch(() => null);
      this.read(cx);
    });
  }

  render() {
    const t = theme();
    const p = props();
    const full = (this.count ?? 0) > 0;
    if (p.place === "rail") {
      // Sized from the rail's icon size (40 is standard).
      const k = p.height / 40;
      return div()
        .id("trash")
        .w(p.width)
        .h(p.height)
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .on_click((_e, cx) => {
          cx.stop_propagation();
          this.open();
        })
        .child(svg("icons/trash-2.svg").size(Math.round(16 * k)).text_color(full ? t.fg : t.muted))
        // Something in it: a small dot on the can, like a full bin.
        .when(full, (el) => el.child(div().absolute().top(9 * k).right(10 * k).size(5).rounded(3).bg(t.fg)));
    }
    if (this.error) {
      return div().px(12).py(10).text_size(12).text_color(t.dim).child("Trash can't be read. Allow Managr to control Finder when asked.");
    }
    const button = (id, label, onClick, strong) =>
      div()
        .id(id)
        .px(10)
        .py(4)
        .rounded(6)
        .text_size(12)
        .text_color(t.fg)
        .when(strong, (el) => el.bg(t.border))
        .hover((s) => s.bg(t.border))
        .on_click(onClick)
        .child(label);
    return v_flex()
      .px(12)
      .py(10)
      .gap(8)
      .child(div().text_size(13).text_color(t.muted).child(describe(this.count)))
      .child(
        h_flex()
          .gap(6)
          .child(button("open", "Open", () => this.open(), false))
          .when(full && !this.confirming, (el) =>
            el.child(button("empty", "Empty Trash", (_e, cx) => {
              this.confirming = true;
              cx.notify();
            }, false)),
          )
          // Emptying can't be undone: a second click, naming what goes.
          .when(full && this.confirming, (el) =>
            el
              .child(button("confirm", `Delete ${describe(this.count)}`, (_e, cx) => this.empty(cx), true))
              .child(button("cancel", "Cancel", (_e, cx) => {
                this.confirming = false;
                cx.notify();
              }, false)),
          ),
      );
  }
}
