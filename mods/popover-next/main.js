// Popover (next): an app's popover as a container mod, opened by apps on
// hover. It shows the mod the popover routes give the app (music,
// calendar, the window preview…) or, with none, the app's tabs (a browser)
// or windows to pick from. Its window fits what it draws (openSurface's
// `fit`), and it closes itself when the pointer leaves both it and the icon.
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { theme, props, pointer, closeWindow, spaces, route, settings, focusWindow, tabs, focusTab, signals, openSignal, dismissSignal } from "managr";
import { appWindows, contentFor, keepsOpen, capped, popRect } from "./pop.js";

// How long the pointer may be away before it closes.
const GRACE = 250;

export default class PopoverNext extends View {
  init(_props, cx) {
    const p = props();
    const windows = appWindows(p.bundle, spaces() ?? []);
    this.content = contentFor(route(p.bundle, "popover"), windows, settings("window").preview, Date.now());
    this.away = 0;
    // What wants you in this app, first in the card; re-read each second.
    this.signals = JSON.stringify(signals().filter((x) => x.app === p.bundle));
    cx.timer.every(1000, (cx) => {
      const now = JSON.stringify(signals().filter((x) => x.app === props().bundle));
      if (now !== this.signals) {
        this.signals = now;
        cx.notify();
      }
    });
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
      const here = popRect(q.at, { width: q.width, height: q.height }, q.fit);
      if (keepsOpen(pointer(), q.anchor, here)) this.away = 0;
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

  // A signal: what it is and its detail. Click runs it (its first action);
  // the × hides it until it's sent again.
  signalRow(sig, t) {
    return div()
      .id(`s-${sig.source}-${sig.id}`)
      .px(8)
      .py(6)
      .flex()
      .items_center()
      .gap(8)
      .rounded(6)
      .hover((s) => s.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        openSignal(sig.source, sig.id);
        closeWindow();
      })
      .child(div().size(8).flex_none().rounded(4).bg(sig.urgency === "high" ? t.alert : t.muted))
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().truncate().text_size(13).text_color(t.fg).child(sig.title))
          .when(Boolean(sig.detail), (el) => el.child(div().truncate().text_size(12).text_color(t.muted).child(sig.detail))),
      )
      .child(
        div()
          .id(`x-${sig.source}-${sig.id}`)
          .size(18)
          .flex_none()
          .flex()
          .items_center()
          .justify_center()
          .rounded(9)
          .text_size(12)
          .text_color(t.dim)
          .hover((s) => s.bg(t.border).text_color(t.fg))
          .on_click((_e, cx) => {
            cx.stop_propagation();
            dismissSignal(sig.source, sig.id);
          })
          .child("×"),
      );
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
    const sigs = JSON.parse(this.signals);
    // Nothing to show (no windows, nothing wanting you): only the app's
    // name, as a tooltip beside the icon (toward it, in this clear window).
    if (!c.mod && !this.tabs?.length && !c.list.length && sigs.length === 0) {
      return div()
        .w(300)
        .flex()
        .when(p.side === "right", (el) => el.justify_end())
        .when(p.fit !== "end", (el) => el.pt(14))
        .child(
          div()
            .px(10)
            .py(5)
            .rounded(8)
            .bg(t.column)
            .border(1)
            .border_color(t.border)
            .text_size(13)
            .font_weight(600)
            .text_color(t.fg)
            .child(p.name),
        );
    }
    const body = c.mod
      ? Mod(c.mod, "content", JSON.stringify({ place: "popover", size: "card", width: 276, height: 0, app: p.bundle, name: p.name, window: c.window ?? null }))
      : this.tabs?.length
        ? this.rows(this.tabs, (x, t) => this.tabRow(x, t), t)
        : this.rows(c.list, (x, t) => this.windowRow(x, t), t);
    return v_flex()
      .w(300)
      .p(12)
      .gap(8)
      .rounded(12)
      .bg(t.column)
      .border(1)
      .border_color(t.border)
      .child(div().px(8).text_size(13).font_weight(600).text_color(t.fg).child(p.name))
      .when(sigs.length > 0, (el) => el.child(v_flex().children(sigs.map((x) => this.signalRow(x, t)))).child(div().h(1).mx(8).bg(t.border)))
      .child(body);
  }
}
