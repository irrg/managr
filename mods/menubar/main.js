// Menu Bar: the menu bar's items (macOS 27), as a rail item. Its card
// lists them; an item with a menu shows its entries, and an entry runs
// without the real menu showing. An item without a menu is pressed.
import { View, div, svg, image } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, menuBarItems, pressItem, itemMenu, runMenuEntry, appIcon, closeWindow, share, battery, openAccessibilitySettings } from "managr";
import { rows, label, fingerprint, symbol } from "./entries.js";

// The helper's error when it lacks Accessibility (broker: "Allow … in Privacy & Security").
const needsAccess = (error) => Boolean(error) && /Privacy & Security/.test(error);

export default class MenuBar extends View {
  init(_props, cx) {
    this.items = [];
    this.seen = "";
    this.error = null;
    this.chosen = null; // { item, menu }
    this.open = new Set();
    this.busy = false; // a refresh is running
    this.failed = null; // a note when an entry didn't run
    if (props().place === "rail") return;
    this.refresh(cx);
    cx.timer.every(2000, (cx) => this.refresh(cx));
  }

  refresh(cx) {
    if (this.busy) return;
    // Waiting on Accessibility: each try starts a new helper, so try less often.
    if (needsAccess(this.error) && (this.waits = (this.waits ?? 0) + 1) % 5 !== 0) return;
    this.busy = true;
    cx.spawn(async (cx) => {
      try {
        // The battery, read once per refresh (not while drawing).
        this.battery = battery();
        const list = await menuBarItems();
        // The battery's level counts too: its item's title never changes.
        const now = fingerprint(list) + JSON.stringify(this.battery);
        if (now !== this.seen || this.error) {
          this.items = list;
          this.seen = now;
          this.error = null;
          cx.notify();
        }
      } catch (e) {
        this.error = String(e?.message ?? e);
        cx.notify();
      } finally {
        this.busy = false;
      }
    });
  }

  done() {
    share("lit", null);
    closeWindow();
  }

  choose(item, cx) {
    cx.spawn(async (cx) => {
      try {
        const menu = await itemMenu(item.id);
        if (menu) {
          this.chosen = { item, menu };
          this.open = new Set();
          this.failed = null;
          cx.notify();
        } else if (await pressItem(item.id)) {
          this.done();
        } else {
          this.error = "Couldn't open that. Try clicking it in the menu bar.";
          cx.notify();
        }
      } catch (e) {
        this.error = String(e?.message ?? e);
        cx.notify();
      }
    });
  }

  run(path, cx) {
    const id = this.chosen.item.id;
    cx.spawn(async (cx) => {
      let ok = false;
      try {
        ok = await runMenuEntry(id, path);
      } catch {}
      if (ok) return this.done();
      this.failed = "Couldn't run that. Try clicking it in the menu bar.";
      cx.notify();
    });
  }

  row(id, t) {
    return div().id(id).h(28).px(12).mx(4).rounded(6).flex().items_center().gap(8).text_size(13).text_color(t.fg);
  }

  icon(item, t) {
    const sym = symbol(item, item.bundle?.includes("battery") ? this.battery : null);
    if (sym) return svg(`icons/${sym.icon}.svg`).size(14).text_color(t.fg);
    const path = item.bundle ? appIcon(item.bundle, 16) : null;
    return path ? image(path).size(16) : svg("icons/panel-top.svg").size(14).text_color(t.muted);
  }

  itemRow(item, t) {
    return this.row(`item-${item.id}`, t)
      .hover((s) => s.bg(t.border))
      .on_click((_e, cx) => this.choose(item, cx))
      .child(this.icon(item, t))
      .child(this.name(item, t));
  }

  // The item's name, with Apple's items' state ("82%") muted after it.
  name(item, t, color = t.fg) {
    const sym = symbol(item, item.bundle?.includes("battery") ? this.battery : null);
    return div()
      .flex_1()
      .min_w(0)
      .flex()
      .gap(6)
      .child(div().min_w(0).truncate().text_color(color).child(sym ? sym.name : label(item)))
      .when(Boolean(sym?.state), (el) => el.child(div().flex_none().text_color(t.muted).child(sym.state)));
  }

  entryRow(r, t) {
    if (r.separator) return div().h(1).mx(12).my(4).bg(t.border);
    return this.row(`entry-${r.key}`, t)
      .pl(12 + r.depth * 14)
      .text_color(r.enabled ? t.fg : t.dim)
      .when(r.enabled, (el) => el.hover((s) => s.bg(t.border)))
      .on_click((_e, cx) => {
        if (!r.enabled) return;
        if (r.submenu) {
          if (this.open.has(r.key)) this.open.delete(r.key);
          else this.open.add(r.key);
          cx.notify();
        } else {
          this.run(r.path, cx);
        }
      })
      .child(div().w(12).text_color(t.muted).child(r.checked ? "✓" : ""))
      .child(div().flex_1().min_w(0).truncate().child(r.title))
      .when(r.submenu, (el) => el.child(div().text_color(t.dim).child(r.open ? "▾" : "▸")));
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") {
      const k = p.height / 40;
      return div()
        .id("menubar")
        .w(p.width)
        .h(p.height)
        .flex()
        .items_center()
        .justify_center()
        .child(svg("icons/panel-top.svg").size(Math.round(16 * k)).text_color(t.muted));
    }
    const note = (text) => div().px(16).py(6).text_size(12).text_color(t.dim).child(text);
    if (this.chosen) {
      const { item, menu } = this.chosen;
      return v_flex()
        .py(2)
        .child(
          this.row("back", t)
            .hover((s) => s.bg(t.border))
            .on_click((_e, cx) => {
              this.chosen = null;
              this.failed = null;
              cx.notify();
            })
            .child(div().text_color(t.muted).child("‹"))
            .child(this.icon(item, t))
            .child(this.name(item, t, t.muted)),
        )
        .child(div().h(1).mx(12).my(4).bg(t.border))
        .when(Boolean(this.failed), (el) => el.child(note(this.failed)))
        .children(rows(menu, this.open).map((r) => this.entryRow(r, t)))
        .when(menu.length === 0, (el) => el.child(note("The menu is empty.")));
    }
    return v_flex()
      .py(2)
      .when(Boolean(this.error) && !needsAccess(this.error), (el) => el.child(note(this.error)))
      .when(needsAccess(this.error), (el) =>
        el.child(note("Allow Managr Menu Bar in Settings › Privacy & Security › System & App Protection Override (it's under recently requested).")).child(
          this.row("open-settings", t)
            .hover((s) => s.bg(t.border))
            .on_click(() => openAccessibilitySettings())
            .child(svg("icons/settings.svg").size(14).text_color(t.fg))
            .child(div().flex_1().child("Open Settings")),
        ),
      )
      .when(!this.error && this.items.length === 0, (el) => el.child(note("No menu bar items (they need macOS 27).")))
      .children(this.items.map((i) => this.itemRow(i, t)));
  }
}
