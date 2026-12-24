// Trash: in the rail with no app, like the Dock's. The icon shows whether
// anything is in it; click opens it in Finder. Its card counts the items
// and empties it, asking once more first: emptying can't be undone.
// Finder is asked through AppleScript (macOS asks once to allow that):
// reading ~/.Trash directly would need Full Disk Access.
import { View, div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { theme, props, settings, appleScript } from "managr";
import { card, button, badge, state } from "managr/ui";
import { describe, parseCount, interval } from "./count.js";

export default class Trash extends View {
  init(_props, cx) {
    this.count = null;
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
    cx.spawn(async (cx) => {
      await appleScript(`tell application "Finder" to empty trash`).catch(() => null);
      this.read(cx);
    });
  }

  render() {
    const t = theme();
    const c = t.component;
    const p = props();
    const full = (this.count ?? 0) > 0;
    if (p.place === "rail") {
      // Sized from the rail's icon size (a setting; 40 is standard).
      const k = p.height / 40;
      const glyph = Math.round(c.icon.size * k);
      // Something in it: a quiet dot on the can's upper corner, like a
      // full bin (it has news, nothing wants you).
      const edge = (side) => (side - glyph) / 2 - c.badge.dot / 2;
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
        .child(svg("icons/trash-2.svg").size(glyph).text_color(full ? t.fg : t.muted))
        .when(full, (el) => el.child(div().absolute().top(edge(p.height)).right(edge(p.width)).child(badge(true, { kind: "quiet" }))));
    }
    if (this.error) {
      return state({ icon: "triangle-alert", error: true, title: "Trash can't be read", hint: "Allow Managr to control Finder when asked." });
    }
    // Emptying can't be undone: Empty Trash acts on its second click, the
    // first naming what goes (managr/ui's destructive button).
    return card(
      { title: "Trash", subtitle: describe(this.count) || null, bare: true },
      h_flex()
        .px(c.row.paddingX)
        .gap(c.button.gap)
        .child(button("Open", { id: "open", onClick: () => this.open() }))
        .when(full, (el) =>
          el.child(
            button("Empty Trash", {
              id: "empty",
              kind: "destructive",
              // A button's label is in Title Case: "Delete 3 Items".
              confirm: `Delete ${describe(this.count).replace(/\bitem/, "Item")}`,
              onClick: (_e, cx) => this.empty(cx),
            }),
          ),
        ),
    );
  }
}
