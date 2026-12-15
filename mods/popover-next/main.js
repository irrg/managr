// Popover (next): an app's popover as a container mod, opened by apps on
// hover. It shows the mod the popover routes give the app (music,
// calendar, the window preview…) or, with none, the app's tabs (a browser)
// or windows to pick from. Its window fits what it draws (openSurface's
// `fit`), and it closes itself when the pointer leaves both it and the icon.
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { theme, props, pointer, closeWindow, spaces, route, settings, focusWindow, tabs, focusTab } from "managr";
import { appWindows, contentFor, keepsOpen, capped } from "./pop.js";

// How long the pointer may be away before it closes.
const GRACE = 250;

export default class PopoverNext extends View {
  init(_props, cx) {
    const p = props();
    const windows = appWindows(p.bundle, spaces() ?? []);
    this.content = contentFor(route(p.bundle, "popover"), windows, settings("window").preview, Date.now());
    this.away = 0;
    // A browser lists its tabs instead of its windows (null: not a browser).
    this.tabs = null;
    if (this.content.list) {
      cx.spawn(async (cx) => {
        try {
          this.tabs = await tabs(p.bundle);
        } catch {
          this.tabs = null;
        }
        cx.notify();
      });
    }
    cx.timer.every(50, () => {
      const q = props();
      const at = { ...q.at, width: q.width, height: q.height };
      if (keepsOpen(pointer(), q.anchor, at)) this.away = 0;
      else if ((this.away += 50) >= GRACE) closeWindow();
    });
  }

  windowRow(w, t) {
    return div()
      .id(`w-${w.window_server_id ?? w.title}`)
      .h(28)
      .px(8)
      .flex()
      .items_center()
      .rounded(6)
      .text_size(13)
      .text_color(t.fg)
      .hover((s) => s.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        focusWindow(w);
        closeWindow();
      })
      .child(div().truncate().child(w.title || "Untitled"));
  }

  tabRow(tab, t) {
    return div()
      .id(`t-${tab.window}-${tab.index}`)
      .h(28)
      .px(8)
      .flex()
      .items_center()
      .rounded(6)
      .text_size(13)
      .text_color(tab.active ? t.fg : t.muted)
      .when(tab.active, (el) => el.font_weight(600))
      .hover((s) => s.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        focusTab(props().bundle, tab);
        closeWindow();
      })
      .child(div().truncate().child(tab.title || tab.url || "Untitled"));
  }

  // Rows, at most MAX_ROWS, then how many more.
  rows(list, row, t) {
    const { shown, more } = capped(list);
    return v_flex()
      .children(shown.map((x) => row(x, t)))
      .when(more > 0, (el) => el.child(div().px(8).pt(4).text_size(12).text_color(t.muted).child(`${more} more`)));
  }

  render() {
    const t = theme();
    const p = props();
    const c = this.content;
    const body = c.mod
      ? Mod(c.mod, "content", JSON.stringify({ place: "popover", size: "card", width: 276, height: 0, app: p.bundle, name: p.name, window: c.window ?? null }))
      : this.tabs?.length
        ? this.rows(this.tabs, (x, t) => this.tabRow(x, t), t)
        : c.list.length
        ? this.rows(c.list, (x, t) => this.windowRow(x, t), t)
        : div().px(8).py(4).text_size(12).text_color(t.muted).child("No windows");
    return v_flex()
      .w(300)
      .p(12)
      .gap(8)
      .rounded(12)
      .bg(t.column)
      .border(1)
      .border_color(t.border)
      .child(div().px(8).text_size(13).font_weight(600).text_color(t.fg).child(p.name))
      .child(body);
  }
}
