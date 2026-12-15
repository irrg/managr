// Apps: an app container. `props().holds` says what it
// holds ("pinned", "unpinned" or "running"; see apps.js). Icons with a dot
// (running; brighter in front) and the Dock's badges; click to switch,
// right-click for a menu. Drawn inside a container, which passes its
// window's `frame` (to place the menu), `width`, and `side` (the screen
// edge it's on, for the dot).
import { View, div, image } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, apps, appIcon, dockBadges, activateApp, settings, openSurface, spaces, signals } from "managr";
import { appsFor, menuFrame, popFrame, badgeFor, dotPlace } from "./apps.js";

// How long the pointer rests on an icon before its popover opens.
const HOVER = 200;

// An absolutely placed div at a dotPlace() position.
function dot(at) {
  let el = div().absolute();
  for (const [k, v] of Object.entries(at)) el = el[k](v);
  return el;
}

export default class Apps extends View {
  init(_props, cx) {
    this.pending = null;
    this.badges = [];
    this.running = JSON.stringify(apps());
    this.signals = JSON.stringify(signals());
    this.readBadges(cx);
    cx.timer.every(1000, (cx) => {
      const now = JSON.stringify(apps());
      const sig = JSON.stringify(signals());
      if (now !== this.running || sig !== this.signals) {
        this.running = now;
        this.signals = sig;
        cx.notify();
      }
    });
    cx.timer.every(3000, (cx) => this.readBadges(cx));
  }

  hover(a, bounds, frame, cx) {
    if (!bounds || !frame || this.pending === a.bundle) return;
    this.pending = a.bundle;
    const anchor = { x: frame.x + bounds.x, y: frame.y + bounds.y, width: bounds.width, height: bounds.height };
    cx.timer.after(HOVER, () => {
      if (this.pending !== a.bundle) return;
      const at = popFrame(anchor);
      openSurface("popover-next", { frame: at, key: "popover", fit: true, props: { bundle: a.bundle, name: a.name, anchor, at: { x: at.x, y: at.y } } });
    });
  }

  readBadges(cx) {
    cx.spawn(async (cx) => {
      try {
        this.badges = await dockBadges();
      } catch {
        this.badges = [];
      }
      cx.notify();
    });
  }

  app(a, t, sigs) {
    const frame = props().frame;
    // What wants you in it (the bus), else the Dock's badge.
    const badge = badgeFor(a.bundle, sigs, a.badge);
    return div()
      .id(`app-${a.bundle}`)
      .relative()
      .size(40)
      .flex_none()
      .on_click((_e, cx) => {
        cx.stop_propagation();
        activateApp(a.bundle);
      })
      // Hover: after a moment, the app's popover beside the icon (a pop-up
      // surface that closes itself once the pointer leaves it and the icon).
      .on_mouse_move((e, cx) => this.hover(a, e.bounds, frame, cx))
      .on_hover((h) => {
        if (!h && this.pending === a.bundle) this.pending = null;
      })
      // Right-click: the menu, a pop-up surface beside the icon.
      .on_mouse_down("right", (e, cx) => {
        cx.stop_propagation();
        this.pending = null;
        if (!e.bounds || !frame || !a.running) return;
        const anchor = { x: frame.x + e.bounds.x, y: frame.y + e.bounds.y, width: e.bounds.width, height: e.bounds.height };
        // Show, Hide and Quit, and a move to each other space.
        const others = (spaces() ?? []).filter((s) => !s.is_active).length;
        const at = menuFrame(anchor, 3 + others);
        openSurface("app-menu", { frame: at, key: "app-menu", props: { bundle: a.bundle, name: a.name, hidden: a.hidden, frame: at } });
      })
      .child(image(a.icon).size(40).when(!a.running, (el) => el.opacity(0.85)))
      .when(a.running, (el) => el.child(dot(dotPlace(props().side)).size(4).rounded(2).bg(a.active ? t.fg : t.dim)))
      .when(Boolean(badge), (el) =>
        el.child(
          div()
            .absolute()
            .top(-2)
            .right(-2)
            .min_w(16)
            .h(16)
            .px(4)
            .rounded(8)
            .bg(badge?.urgent ? t.alert : t.muted)
            .flex()
            .items_center()
            .justify_center()
            .text_size(10)
            .font_weight(700)
            .text_color(t.column)
            .child(badge?.text ?? ""),
        ),
      );
  }

  render() {
    const t = theme();
    const pinned = settings("windows").pinned ?? [];
    const list = appsFor(props().holds ?? "running", JSON.parse(this.running), pinned, this.badges, appIcon);
    const sigs = JSON.parse(this.signals);
    return v_flex().w_full().items_center().gap(10).children(list.map((a) => this.app(a, t, sigs)));
  }
}
