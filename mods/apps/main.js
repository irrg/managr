// Apps: an app container. `props().holds` says what it
// holds ("pinned", "unpinned" or "running"; see apps.js). Icons with a dot
// (running; brighter in front) and the Dock's badges; click to switch,
// right-click for a menu. An app the rail's `routes` give a mod (Music,
// Calendar) shows that mod in its icon's place. Drawn inside a container,
// which passes its window's `frame` (to place the menu), `width`, `icon`
// (the icon size), `side` (the screen edge it's on, for the dot) and
// `wide` (names beside the icons).
import { View, div, image } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, props, apps, appIcon, dockBadges, activateApp, settings, openSurface, spaces, signals, route, lastSpaces, focusWindow, switchSpace, moveWindowToSpace, appName, openSurfaceKey } from "managr";
import { Mod } from "managr-ui";
import { appsFor, menuFrame, popFrame, badgeFor, dotPlace, routedProps, clickPlan } from "./apps.js";

// How long the pointer rests on an icon before its popover opens. Once a
// popover is open, moving to another icon switches at once.
const HOVER = 150;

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
      // Which space shows, and which apps have windows where.
      const where = JSON.stringify((spaces() ?? []).map((s) => [s.is_active, s.windows.map((w) => w.bundle_id)]));
      if (now !== this.running || sig !== this.signals || where !== this.where) {
        this.running = now;
        this.signals = sig;
        this.where = where;
        cx.notify();
      }
    });
    cx.timer.every(3000, (cx) => this.readBadges(cx));
  }

  hover(a, bounds, frame, cx) {
    if (!bounds || !frame || this.pending === a.bundle) return;
    this.pending = a.bundle;
    const anchor = { x: frame.x + bounds.x, y: frame.y + bounds.y, width: bounds.width, height: bounds.height };
    cx.timer.after(openSurfaceKey("popover") ? 0 : HOVER, () => {
      if (this.pending !== a.bundle) return;
      const { frame: at, fit } = popFrame(anchor, props().side);
      openSurface("popover-next", { frame: at, key: "popover", fit, props: { bundle: a.bundle, name: a.name, anchor, at, fit, side: props().side, wide: Boolean(props().wide) } });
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

  // An app's name when it isn't running (looked up once).
  nameOf(bundle) {
    this.names ??= new Map();
    if (!this.names.has(bundle)) this.names.set(bundle, appName(bundle));
    return this.names.get(bundle);
  }

  // A click, as the Rust Rail handles it (see clickPlan).
  click(a) {
    const pinned = (settings("windows").pinned ?? []).includes(a.bundle);
    const plan = clickPlan(a.bundle, spaces() ?? [], pinned);
    if (plan.open) activateApp(plan.open);
    else if (plan.bring) {
      moveWindowToSpace(plan.bring.window_server_id, plan.to);
      focusWindow(plan.bring);
    } else {
      if (plan.switchTo != null) switchSpace(plan.switchTo);
      focusWindow(plan.focus);
    }
  }

  app(a, t, sigs) {
    const frame = props().frame;
    const size = props().icon ?? 40;
    // What wants you in it (the bus), else the Dock's badge.
    const badge = badgeFor(a.bundle, sigs, a.badge);
    const wide = Boolean(props().wide) && props().side !== "bottom";
    // A mod in the icon's place, when the rail's routes give the app one.
    const routed = route(a.bundle, "rail");
    const face = routed
      ? div().size(size).child(Mod(routed, `rail:${a.bundle}:${routed}`, JSON.stringify(routedProps(size, a.bundle, a.name))))
      : image(a.icon).size(size).when(!a.running, (el) => el.opacity(0.85));
    const box = div().relative().size(size).flex_none().child(face);
    return div()
      .id(`app-${a.bundle}`)
      .relative()
      .flex_none()
      .when(!wide, (el) => el.size(size))
      .when(wide, (el) => el.w_full().h(size).px(10).flex().items_center().gap(10))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        this.click(a);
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
        // Its windows, then what you can do with the app (app-menu).
        const { frame: at, fit } = menuFrame(anchor, props().side);
        openSurface("app-menu", { frame: at, key: "app-menu", fit, props: { bundle: a.bundle, name: a.name, running: a.running, at, fit } });
      })
      .child(
        box.when(Boolean(badge), (el) =>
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
        ),
      )
      .when(wide, (el) => el.child(div().flex_1().min_w(0).truncate().text_size(13).text_color(a.running ? t.fg : t.muted).child(a.name)))
      .when(a.running, (el) => el.child(dot(dotPlace(props().side, size)).size(4).rounded(2).bg(a.active ? t.fg : t.dim)));
  }

  render() {
    const t = theme();
    const w = settings("windows");
    const pinned = w.pinned ?? [];
    const where = { spaces: spaces() ?? [], spaceApps: (w.spaces ?? []).map((s) => s.apps ?? []), allSpaces: w.all_spaces ?? [], lastSpaces: lastSpaces() };
    // Icons drawn at the rail's icon size, so they stay sharp.
    const size = props().icon ?? 40;
    const list = appsFor(props().holds ?? "running", JSON.parse(this.running), pinned, this.badges, (b) => appIcon(b, size), where).map((a) => ({
      ...a,
      name: a.running ? a.name : this.nameOf(a.bundle),
      icon: appIcon(a.bundle, size),
    }));
    const sigs = JSON.parse(this.signals);
    // A row on the bottom rail, a column on the sides.
    const box = props().side === "bottom" ? h_flex().h_full() : v_flex().w_full();
    // Space between icons as in the Dock (2 at 40 pt); rows when wide.
    return box.items_center().gap(Math.round(size / 20)).children(list.map((a) => this.app(a, t, sigs)));
  }
}
