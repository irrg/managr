// Apps: an app container, a section of the rail (or part of one).
// `props().holds` says what it holds: "kept" (a section's kept list,
// `apps`, less what earlier sections `claimed`) or "space" (the running
// apps no section claims); see apps.js. `section` is the section's index
// in the rail's `sections` (0 for the default rail, whose list is the
// windows mod's `pinned`): dragging and Keep in Rail write that list.
// Icons with a dot
// (running; brighter in front) and signal badges; click to switch,
// right-click for a menu. An app the rail's `routes` give a mod (Music,
// Calendar) shows that mod in its icon's place. Drawn inside a container,
// which passes its window's `frame` (to place the menu), `width`, `icon`
// (the icon size), `side` (the screen edge it's on, for the dot) and
// `wide` (names beside the icons).
import { View, div, image, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, props, apps, appIcon, activateApp, settings, openSurface, windows, raiseWindow, signals, route, request, appName, openSurfaceKey, pointer, shared, share, appOrder, setAppOrder, setSetting, tileOf, agents } from "managr";
import { Mod } from "managr-ui";
import { appsFor, hereFrom, hereKey, SPACE_KEY, menuFrame, popFrame, badgeFor, dotPlace, routedProps, clickPlan, draggedOut, dropSlot, reordered, sortByOrder, herdrBadge, initials, MOTION_MS, motionState, inMotion, motionTick, keptSource, keptWrites, dropPlan, keepItem, liveKeep, keptExactly } from "./apps.js";

// What's here: the space a spaces provider shares, else every app with a
// window (see hereFrom).
const here = () => hereFrom(shared(SPACE_KEY), windows() ?? []);

// What this copy holds ("pinned", the old name, is "kept"), its section,
// and its group: the gap a drag opens is in one group at a time.
const holds = () => (props().holds === "pinned" ? "kept" : props().holds ?? "space");
const section = () => (typeof props().section === "number" ? props().section : 0);
const group = () => `${section()}:${holds()}`;

// Where the kept lists live, as written now (see keptSource).
const source = () => keptSource(settings("rail").sections, settings("windows").pinned);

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
    this.running = JSON.stringify(apps());
    this.signals = JSON.stringify(signals());
    cx.timer.every(1000, (cx) => {
      const now = JSON.stringify(apps());
      const sig = JSON.stringify(signals());
      // herdr's agents, for Herdr's badge.
      const ag = JSON.stringify(herdrBadge(agents()));
      if (ag !== this.herdr) {
        this.herdr = ag;
        cx.notify();
      }
      // What's here (which space shows, which apps have windows where).
      const where = hereKey(here());
      if (now !== this.running || sig !== this.signals || where !== this.where) {
        this.running = now;
        this.signals = sig;
        this.where = where;
        cx.notify();
      }
    });
    // Dragging apps (to reorder, pin, unpin, or out to remove), shared
    // with the other app groups through `app-drag` and `app-drop`.
    this.press = null;
    this.drop = null;
    this.lifted = null;
    // Apps coming and going in "this space" (see inMotion).
    this.motion = motionState();
    let tick = 0;
    cx.timer.every(33, (cx) => {
      tick += 1;
      this.dragTick(cx);
      // A new space (or a window opening here) shows within a tenth of a
      // second, not on the next second's check.
      if (tick % 3 === 0) {
        const where = hereKey(here());
        if (where !== this.where) {
          this.where = where;
          cx.notify();
        }
      }
      if (motionTick(this.motion)) cx.notify();
    });
  }

  // A press on an app: a drag once it moves a few points.
  pressed(a) {
    const p = pointer();
    this.press = { bundle: a.bundle, name: a.name, icon: a.icon, kept: holds() === "kept" && keptExactly(source(), section(), a.bundle), from: group(), x: p.x, y: p.y, dragging: false };
  }

  dragTick(cx) {
    const d = this.press;
    // The pointer only matters while a press is on.
    if (d) {
      const p = pointer();
      if (!p.buttons) {
        if (d.dragging) this.finish();
        this.press = null;
      } else if (!d.dragging && Math.hypot(p.x - d.x, p.y - d.y) > 4) {
        d.dragging = true;
        this.pending = null;
        // `pinned` for the drag ghost: it says Remove once a kept app is out.
        share("app-drag", { bundle: d.bundle, pinned: d.kept, holds: holds(), section: section(), from: d.from, out: false });
        const size = props().icon ?? 40;
        openSurface("drag-ghost", { frame: { x: p.x - size / 2, y: p.y - size / 2, width: 80, height: size + 24 }, key: "drag", props: { icon: d.icon, iconSize: size } });
      } else if (d.dragging) {
        const drag = shared("app-drag");
        const out = d.kept && draggedOut(props().rail ?? props().frame, props().side, p);
        if (drag && drag.out !== out) share("app-drag", { ...drag, out });
      }
    }
    // This group's gap and the app lifted out of it, as the drag stands.
    const drag = shared("app-drag");
    const drop = shared("app-drop");
    const slot = drag && drop && drop.group === group() ? drop.slot : null;
    const lifted = drag?.bundle ?? null;
    // The app whose popover or menu is open.
    const lit = shared("lit");
    if (slot !== this.drop || lifted !== this.lifted || lit !== this.lit) {
      this.drop = slot;
      this.lifted = lifted;
      this.lit = lit;
      cx.notify();
    }
  }

  // Let go: dropped in a group's gap (a kept list, or the running apps),
  // or out of the rail (a kept app leaves its list), or anywhere else (it
  // goes back). See dropPlan.
  finish() {
    const drag = shared("app-drag");
    // A gap counts only if the button came up over the rail: let go
    // elsewhere, the last gap shown may be stale (the pointer left without
    // the rail seeing it go).
    const rail = props().rail ?? props().frame;
    const at = pointer();
    const over = rail && at.x >= rail.x && at.x <= rail.x + rail.width && at.y >= rail.y && at.y <= rail.y + rail.height;
    const drop = over ? shared("app-drop") : null;
    share("app-drag", null);
    share("app-drop", null);
    this.dropped = Date.now();
    if (!drag) return;
    const src = source();
    const plan = dropPlan(src, drag, drop);
    if (!plan) return;
    for (const w of keptWrites(src, plan.lists)) setSetting(w.key, w.value, w.block);
    if (plan.order) setAppOrder(reordered(appOrder(), drop.shown ?? [], drag.bundle, drop.slot));
  }

  // The pointer over this group mid-drag: which gap it's nearest.
  over(e, list) {
    const drag = shared("app-drag");
    if (!drag || !e.bounds) return;
    const flat = props().side === "bottom";
    const size = props().icon ?? 40;
    const offset = flat ? e.position.x - e.bounds.x : e.position.y - e.bounds.y;
    const shown = list.filter((a) => a.bundle !== drag.bundle).map((a) => a.bundle);
    const slot = dropSlot(offset, size + Math.round(size / 20), shown.length);
    const drop = shared("app-drop");
    if (drop?.group !== group() || drop.slot !== slot) share("app-drop", { group: group(), section: section(), holds: holds(), slot, shown });
  }

  hover(a, bounds, frame, cx) {
    // No popovers mid-drag.
    if (!bounds || !frame || this.pending === a.bundle || this.press?.dragging || shared("app-drag")) return;
    this.pending = a.bundle;
    const anchor = { x: frame.x + bounds.x, y: frame.y + bounds.y, width: bounds.width, height: bounds.height };
    cx.timer.after(openSurfaceKey("popover") ? 0 : HOVER, () => {
      if (this.pending !== a.bundle) return;
      const { frame: at, fit } = popFrame(anchor, props().side);
      // A tile is on screen already: hovering only names it (not when
      // wide, where its name shows).
      if (a.tile) {
        if (!props().wide) openSurface("tag", { frame: at, key: "popover", fit, props: { title: a.name, anchor, side: props().side, width: at.width } });
        return;
      }
      share("lit", a.bundle);
      openSurface("popover", { frame: at, key: "popover", fit, props: { bundle: a.bundle, name: a.name, anchor, at, fit, side: props().side, wide: Boolean(props().wide) } });
    });
  }

  // An app's row, clear while it's new and fading in from the next frame.
  slot(row, a, phase) {
    return div()
      .id(`slot-${a.bundle}`)
      .flex_none()
      // Wide, the row spans the rail (else it centers at its own width).
      .when(Boolean(props().wide) && props().side !== "bottom", (el) => el.w_full())
      .opacity(phase === "open" ? 1 : 0)
      .transition("opacity", MOTION_MS)
      .child(row);
  }

  // An app's name when it isn't running (looked up once).
  nameOf(bundle) {
    this.names ??= new Map();
    if (!this.names.has(bundle)) this.names.set(bundle, appName(bundle));
    return this.names.get(bundle);
  }

  // A click (see clickPlan).
  click(a) {
    // A tile: its window comes forward.
    if (a.tile) return raiseWindow(a.window.id);
    // A kept app's window elsewhere is brought here, as the Dock's are.
    const plan = clickPlan(a.bundle, here().list, holds() === "kept", windows() ?? []);
    if (plan.open) activateApp(plan.open);
    else if (plan.raise) raiseWindow(plan.raise.id);
    else if (plan.bring != null) {
      // Through the spaces provider: here, then forward, in one request.
      request("spaces", "bring", { window: plan.bring, index: plan.to });
    } else request("spaces", "focus", { window: plan.focus });
  }

  app(a, t, sigs) {
    const frame = props().frame;
    const size = props().icon ?? 40;
    // What wants you in it (the bus).
    const badge = badgeFor(a.bundle, sigs);
    const wide = Boolean(props().wide) && props().side !== "bottom";
    // A mod in the icon's place, when the rail's routes give the app one.
    const routed = route(a.bundle, "rail");
    const face = a.tile
      ? // A tile: its mod's icon on the app icon's shape, filled while it's
        // the focused window.
        div()
          .relative()
          .size(size)
          .flex()
          .items_center()
          .justify_center()
          .child(div().absolute().top(size * 0.1).left(size * 0.1).size(size * 0.8).rounded(size * 0.175).when(a.active, (el) => el.bg(t.tile)))
          .child(svg(`icons/${a.icon}.svg`).size(Math.round(size / 2)).text_color(a.active ? t.fg : t.muted))
      : routed
        ? div().size(size).child(Mod(routed, `rail:${a.bundle}:${routed}`, JSON.stringify(routedProps(size, a.bundle, a.name))))
        : a.icon
          ? image(a.icon).size(size).when(!a.running, (el) => el.opacity(0.85))
          : // No icon: its initials on a square.
            div()
              .size(size)
              .flex()
              .items_center()
              .justify_center()
              .child(
                div()
                  .size(Math.round(size * 0.6))
                  .rounded(Math.round(size * 0.15))
                  .bg(t.muted)
                  .flex()
                  .items_center()
                  .justify_center()
                  .text_size(Math.round(size * 0.28))
                  .font_weight(600)
                  .text_color(t.column)
                  .child(initials(a.name)),
              );
    // Herdr: how its agents are doing, on the icon's corner.
    const agentBadge = a.name?.toLowerCase() === "herdr" ? JSON.parse(this.herdr ?? "null") : null;
    const box = div()
      .relative()
      .size(size)
      .flex_none()
      .child(face)
      .when(Boolean(agentBadge), (el) =>
        el.child(
          div()
            .absolute()
            .bottom(-2)
            .right(-2)
            .rounded(8)
            .bg(t.rail)
            .child(svg(`icons/${agentBadge?.icon}.svg`).size(14).text_color(agentBadge?.urgent ? t.alert : t.fg)),
        ),
      );
    return div()
      .id(`app-${a.bundle}`)
      .relative()
      .flex_none()
      .when(!wide, (el) => el.size(size))
      // Wide, the whole row lights on hover and while its popover is open.
      .when(wide, (el) =>
        el
          .w_full()
          .h(size)
          .px(10)
          .flex()
          .items_center()
          .gap(10)
          .rounded(8)
          .hover((st) => st.bg(t.tile))
          .when(this.lit === a.bundle, (el) => el.bg(t.tile)),
      )
      .on_mouse_down("left", () => this.pressed(a))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        // Not the release that ends a drag.
        if (this.dropped && Date.now() - this.dropped < 300) return;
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
        if (!e.bounds || !frame) return;
        const anchor = { x: frame.x + e.bounds.x, y: frame.y + e.bounds.y, width: e.bounds.width, height: e.bounds.height };
        // Its windows, then what you can do with the app (app-menu); a
        // tile's menu offers Close.
        const { frame: at, fit } = menuFrame(anchor, props().side);
        share("lit", a.bundle);
        const tile = a.tile ? { pid: a.window.pid, title: a.name } : null;
        // Keep in Rail or Remove from Rail acts on this section's list.
        const keep = keepItem(source(), section(), holds(), a.bundle);
        openSurface("app-menu", { frame: at, key: "app-menu", fit, props: { bundle: a.bundle, name: a.name, running: a.running, tile, keep, at, fit } });
      })
      .child(
        box.when(Boolean(badge), (el) =>
          el.child(
            // A 14 pt pill on the box's corner, red when
            // urgent, else a dark grey, white digits a point low.
            div()
              .absolute()
              .top(0)
              .right(0)
              .min_w(14)
              .h(14)
              .px(3)
              .pt(1)
              .rounded(7)
              .bg(badge?.urgent ? t.alert : t.quiet)
              .flex()
              .items_center()
              .justify_center()
              .text_size(9)
              .font_weight(600)
              .text_color(t.onAlert)
              .child(badge?.text ?? ""),
          ),
        ),
      )
      .when(wide, (el) => el.child(div().flex_1().min_w(0).truncate().text_size(13).text_color(a.running ? t.fg : t.muted).child(a.name)))
      .when(a.running, (el) => el.child(dot(dotPlace(props().side, size)).size(4).rounded(2).bg(a.active ? t.fg : t.dim)));
  }

  render() {
    const t = theme();
    // The kept list (the windows mod's pinned apps without sections: the
    // default rail), and what other sections claim: read from the settings
    // as they are now, so a drop or Keep in Rail shows at once, not when
    // the rail next draws. Its props as it last drew are the fallback.
    const pinned = settings("windows").pinned ?? [];
    const live = typeof props().section === "number" ? liveKeep(source(), section(), holds()) : null;
    const keep = live ?? { apps: Array.isArray(props().apps) ? props().apps : pinned, claimed: Array.isArray(props().claimed) ? props().claimed : holds() === "kept" ? [] : pinned };
    const where = { here: here(), tileOf };
    // Icons drawn at the rail's icon size, so they stay sharp.
    const size = props().icon ?? 40;
    const list = appsFor(holds(), JSON.parse(this.running), keep, [], (b) => appIcon(b, size), where).map((a) => ({
      ...a,
      name: a.tile || a.running ? a.name : this.nameOf(a.bundle),
      // A tile's icon is its mod's (a Lucide name); an app's, drawn at
      // the icon size (null: it has none).
      icon: a.tile ? a.icon : appIcon(a.bundle, size),
    }));
    // The running apps keep the order they were dragged into.
    const ordered = holds() === "space" ? sortByOrder(list, appOrder()) : list;
    const sigs = JSON.parse(this.signals);
    const flat = props().side === "bottom";
    // The app being dragged leaves its place, and a gap opens where it would
    // land, as in the Dock.
    const shown = ordered.filter((a) => a.bundle !== this.lifted);
    // Apps new to this space fade in as spaces switch (not mid-drag, where
    // the gap does the moving).
    const rows =
      holds() === "space" && !this.lifted && this.drop === null
        ? inMotion(this.motion, shown).map(({ app, phase }) => this.slot(this.app(app, t, sigs), app, phase))
        : shown.map((a) => this.app(a, t, sigs));
    if (this.drop !== null) rows.splice(Math.min(this.drop, rows.length), 0, div().id("gap").flex_none().size(size));
    // A row on the bottom rail, a column on the sides; never empty, so an
    // app can be dropped into it.
    const box = flat ? h_flex().h_full().min_w(16) : v_flex().w_full().min_h(16);
    // Space between icons as in the Dock (2 at 40 pt); rows when wide.
    return box
      .id(`apps-${holds()}-${section()}`)
      .items_center()
      .gap(Math.round(size / 20))
      .on_mouse_move((e) => this.over(e, ordered))
      .on_hover((h) => {
        const drop = shared("app-drop");
        if (!h && drop?.group === group()) share("app-drop", null);
      })
      .children(rows);
  }
}
