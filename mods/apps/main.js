// Apps: an app container. `props().holds` says what it
// holds ("pinned", "unpinned" or "running"; see apps.js). Icons with a dot
// (running; brighter in front) and the Dock's badges; click to switch,
// right-click for a menu. Drawn inside a container, which passes its
// window's `frame` (to place the menu) and `width`.
import { View, div, image } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, apps, appIcon, dockBadges, activateApp, settings, openSurface, spaces } from "managr";
import { appsFor, menuFrame } from "./apps.js";

export default class Apps extends View {
  init(_props, cx) {
    this.badges = [];
    this.running = JSON.stringify(apps());
    this.readBadges(cx);
    cx.timer.every(1000, (cx) => {
      const now = JSON.stringify(apps());
      if (now !== this.running) {
        this.running = now;
        cx.notify();
      }
    });
    cx.timer.every(3000, (cx) => this.readBadges(cx));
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

  app(a, t) {
    const frame = props().frame;
    return div()
      .id(`app-${a.bundle}`)
      .relative()
      .size(40)
      .flex_none()
      .on_click((_e, cx) => {
        cx.stop_propagation();
        activateApp(a.bundle);
      })
      // Right-click: the menu, a pop-up surface beside the icon.
      .on_mouse_down("right", (e, cx) => {
        cx.stop_propagation();
        if (!e.bounds || !frame || !a.running) return;
        const anchor = { x: frame.x + e.bounds.x, y: frame.y + e.bounds.y, width: e.bounds.width, height: e.bounds.height };
        // Show, Hide and Quit, and a move to each other space.
        const others = (spaces() ?? []).filter((s) => !s.is_active).length;
        const at = menuFrame(anchor, 3 + others);
        openSurface("app-menu", { frame: at, key: "app-menu", props: { bundle: a.bundle, name: a.name, hidden: a.hidden, frame: at } });
      })
      .child(image(a.icon).size(40).when(!a.running, (el) => el.opacity(0.85)))
      .when(a.running, (el) => el.child(div().absolute().bottom(-5).left(18).size(4).rounded(2).bg(a.active ? t.fg : t.dim)))
      .when(Boolean(a.badge), (el) =>
        el.child(
          div()
            .absolute()
            .top(-2)
            .right(-2)
            .min_w(16)
            .h(16)
            .px(4)
            .rounded(8)
            .bg(t.alert)
            .flex()
            .items_center()
            .justify_center()
            .text_size(10)
            .font_weight(700)
            .text_color(t.column)
            .child(a.badge),
        ),
      );
  }

  render() {
    const t = theme();
    const pinned = settings("windows").pinned ?? [];
    const list = appsFor(props().holds ?? "running", JSON.parse(this.running), pinned, this.badges, appIcon);
    return v_flex().w_full().items_center().gap(10).children(list.map((a) => this.app(a, t)));
  }
}
