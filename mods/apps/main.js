// Apps: an app container, a section of the rail (or part of one).
// `props().holds` says what it holds: "kept" (a section's kept list,
// `apps`, less what earlier sections `claimed`) or "space" (the running
// apps no section claims); see apps.js. An empty section (kept apps, not
// the running section's, `running` false) shows a drop zone an icon long. `section` is the section's index
// in the rail's `sections` (0 for the default rail, whose list is the
// windows mod's `pinned`): dragging and Keep in Rail write that list.
// Icons with a dot
// (running; brighter in front) and signal badges; click to switch,
// right-click for a menu. An app the rail's `routes` give a mod (Music,
// Calendar) shows that mod in its icon's place. Drawn inside a container,
// which passes its window's `frame` (to place the menu), `width`, `icon`
// (the icon size) and `side` (the screen edge it's on, for the dot).
import { View, div, image, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, props, apps, appIcon, activateApp, settings, openSurface, windows, raiseWindow, signals, route, request, appName, openSurfaceKey, pointer, shared, share, appOrder, setAppOrder, setSetting, tileOf, agents } from "managr";
import { Mod } from "managr-ui";
import { badge as badgeOf } from "managr/ui";
import { appsFor, hereFrom, hereKey, SPACE_KEY, menuFrame, popFrame, badgeFor, dotPlace, routedProps, iconShape, iconGap, clickPlan, draggedOut, dropSlot, reordered, sortByOrder, herdrBadge, initials, MOTION_MS, motionState, inMotion, motionTick, keptSource, keptWrites, dropPlan, keepItem, liveKeep, keptExactly } from "./apps.js";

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
      // The app whose card is open is lit (the popover and the app menu
      // share which).
      const lit = shared("lit");
      if (lit !== this.lit) {
        this.lit = lit;
        cx.notify();
      }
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
    if (slot !== this.drop || lifted !== this.lifted) {
      this.drop = slot;
      this.lifted = lifted;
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
    const slot = dropSlot(offset, size + iconGap(size), shown.length);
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
      const { frame: at, fit } = popFrame(anchor, props().side, theme().component.card.width);
      // A tile is on screen already: hovering only names it.
      if (a.tile) {
        openSurface("tag", { frame: at, key: "popover", fit, props: { title: a.name, anchor, side: props().side, width: at.width } });
        return;
      }
      share("lit", a.bundle);
      openSurface("popover", { frame: at, key: "popover", fit, props: { bundle: a.bundle, name: a.name, anchor, at, fit, side: props().side } });
    });
  }

  // The drop zone of an empty section: the app icon's shape, outlined.
  zone(size, t) {
    const lit = this.drop !== null;
    const shape = iconShape(size);
    return div()
      .id("drop-zone")
      .flex_none()
      .size(size)
      .flex()
      .items_center()
      .justify_center()
      .child(
        div()
          .size(Math.round(shape.size))
          .rounded(Math.round(shape.radius))
          .border(t.component.line.width)
          .border_color(lit ? t.muted : t.border)
          .when(lit, (el) => el.bg(t.selected)),
      );
  }

  // An app's row, clear while it's new and fading in from the next frame.
  slot(row, a, phase) {
    return div()
      .id(`slot-${a.bundle}`)
      .flex_none()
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
    const c = t.component;
    const frame = props().frame;
    const size = props().icon ?? 40;
    // The app icon's shape in its box (the icon size is a setting).
    const shape = iconShape(size);
    // What wants you in it (the bus).
    const badge = badgeFor(a.bundle, sigs);
    // A mod in the icon's place, when the rail's routes give the app one.
    const routed = route(a.bundle, "rail");
    // Its card is open: the wash behind the glyph (the design's current
    // card), in the icon's shape.
    const lit = this.lit === a.bundle || (a.tile && a.active);
    const wash = div().absolute().top(shape.inset).left(shape.inset).size(shape.size).rounded(shape.radius).bg(t.selected);
    const face = a.tile
      ? // A tile: its mod's icon on the app icon's shape, lit while it's
        // the focused window.
        div()
          .relative()
          .size(size)
          .flex()
          .items_center()
          .justify_center()
          .child(svg(`icons/${a.icon}.svg`).size(Math.round(size / 2)).text_color(a.active ? t.fg : t.muted))
      : routed
        ? div().size(size).child(Mod(routed, `rail:${a.bundle}:${routed}`, JSON.stringify(routedProps(size, a.bundle, a.name))))
        : a.icon
          ? image(a.icon).size(size)
          : // No icon: its initials on an icon tile (a fill and its glyph),
            // its corners and glyph as big against it as the theme's icon
            // tiles'.
            div()
              .size(size)
              .flex()
              .items_center()
              .justify_center()
              .child(
                div()
                  .size(Math.round(shape.size))
                  .rounded(Math.round((c.icon.tileRadius * shape.size) / c.icon.tileSize))
                  .bg(t.iconGray)
                  .flex()
                  .items_center()
                  .justify_center()
                  .font_family(t.font)
                  .text_size(Math.round((shape.size * c.icon.tileGlyph) / c.icon.tileSize))
                  .font_weight(t.type.headline.weight)
                  .text_color(t.onIcon)
                  .child(initials(a.name)),
              );
    // Herdr: how its agents are doing. Working: a loader on a rail-coloured
    // circle at the icon's lower corner; failed: a cross there, in danger.
    // Waiting on you: it wants you, an alert dot at the upper corner (a
    // signal's count takes that place first).
    const herd = a.name?.toLowerCase() === "herdr" ? JSON.parse(this.herdr ?? "null") : null;
    const working = Boolean(herd) && !herd.urgent;
    const wants = badge ? badgeOf(Number(badge.text), { kind: badge.urgent ? "alert" : "quiet" }) : herd?.urgent ? badgeOf(true) : null;
    const ring = c.icon.smallSize + 2 * t.space["1"];
    const corner = shape.inset - ring / 2;
    const box = div()
      .relative()
      .size(size)
      .flex_none()
      .when(lit, (el) => el.child(wash))
      .child(face)
      .when(working, (el) =>
        el.child(
          div()
            .absolute()
            .bottom(corner)
            .right(corner)
            .size(ring)
            .rounded(t.radius.full)
            .bg(t.rail)
            .flex()
            .items_center()
            .justify_center()
            .child(svg(`icons/${herd?.icon}.svg`).size(c.icon.smallSize).text_color(herd?.failed ? t.danger : t.fg)),
        ),
      )
      // The badge on the box's upper corner: a count, or a dot.
      // Centred on the shape's corner, as the design draws it.
      .when(Boolean(wants), (el) => el.child(div().absolute().top(shape.inset - c.badge.height / 2).right(shape.inset - c.badge.height / 2).child(wants)));
    return div()
      .id(`app-${a.bundle}`)
      .relative()
      .flex_none()
      .size(size)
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
        const { frame: at, fit } = menuFrame(anchor, props().side, theme().component.menu.width);
        share("lit", a.bundle);
        const tile = a.tile ? { pid: a.window.pid, title: a.name } : null;
        // Keep in Rail or Remove from Rail acts on this section's list.
        const keep = keepItem(source(), section(), holds(), a.bundle);
        openSurface("app-menu", { frame: at, key: "app-menu", fit, props: { bundle: a.bundle, name: a.name, running: a.running, tile, keep, at, fit } });
      })
      .child(box)
      // Running: a dot beside it, in fg while it's in front.
      .when(a.running, (el) =>
        el.child(dot(dotPlace(props().side, size, c.rail.dot)).size(c.rail.dot).rounded(t.radius.full).bg(a.active ? t.fg : t.dim)),
      );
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
    // An empty section (kept apps, not the running section's): a drop
    // zone an icon long, its outline faint, lit while an app would land in
    // it. Once it holds an app, the outline goes.
    if (holds() === "kept" && props().running !== true && shown.length === 0) rows.push(this.zone(size, t));
    else if (this.drop !== null) rows.splice(Math.min(this.drop, rows.length), 0, div().id("gap").flex_none().size(size));
    // A row on the bottom rail, a column on the sides; never empty, so an
    // app can be dropped into it.
    const box = flat ? h_flex().h_full().min_w(t.component.icon.size) : v_flex().w_full().min_h(t.component.icon.size);
    // Space between icons as in the Dock (iconGap: 2 at 40 pt).
    return box
      .id(`apps-${holds()}-${section()}`)
      .items_center()
      .gap(iconGap(size))
      .on_mouse_move((e) => this.over(e, ordered))
      .on_hover((h) => {
        const drop = shared("app-drop");
        if (!h && drop?.group === group()) share("app-drop", null);
      })
      .children(rows);
  }
}
