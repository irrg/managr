// App menu: an app's right-click menu as a pop-up surface, drawn and run
// entirely here (its items: menu.js). The apps mod
// opens it with openSurface(), passing the app, where the menu sits (`at`)
// and which end stays put as it fits its rows (`fit`); it acts on the app
// and closes itself, or closes on a press anywhere outside it.
import { View, div, svg } from "gpui-kit";
import { v_flex } from "gpui-base";
import {
  theme,
  screens,
  props,
  pointer,
  closeWindow as closeOwn,
  activateApp,
  hideApp,
  quitApp,
  revealApp,
  spaces,
  windows,
  raiseWindow,
  moveWindowToSpace,
  focusWindow,
  switchSpace,
  settings,
  setSetting,
  route,
  openTile,
  closeTile,
  shared,
  share,
} from "managr";
import { menuItems, menuEffect, outside, menuRect, ROW, PAD } from "./menu.js";

// Closes this window, and the row it lit stops being lit.
function closeWindow() {
  if (shared("lit") === props().bundle) share("lit", null);
  closeOwn();
}

export default class AppMenu extends View {
  init(_props, cx) {
    // A press outside: polled, as the pointer is anywhere on screen. The
    // press that opened the menu is let go of first.
    this.armed = false;
    cx.timer.every(50, () => {
      const p = pointer();
      const q = props();
      if (!p.buttons) this.armed = true;
      else if (this.armed && q.at && outside(menuRect(q.at, { width: q.width, height: q.height }, q.fit, screens().find((x) => x.main)?.visible), p)) closeWindow();
    });
  }

  // What the menu works from: the window engine's spaces and the windows
  // mod's settings.
  state() {
    const w = settings("windows");
    // Its own mod (Music, Calendar) can be a tile; the window picture can't.
    const own = route(props().bundle, "popover");
    return {
      spaces: spaces() ?? [],
      defs: w.spaces ?? [],
      pinned: w.pinned ?? [],
      allSpaces: w.all_spaces ?? [],
      tile: own && own !== "window" ? own : null,
      windows: windows() ?? [],
    };
  }

  run(item, state) {
    const { bundle } = props();
    const id = item.id;
    if (item.window && item.space == null) raiseWindow(item.window.id);
    else if (item.window) {
      const active = state.spaces.find((s) => s.is_active);
      if (active && item.space !== active.index) switchSpace(item.space);
      focusWindow(item.window);
    } else if (id === "open") activateApp(bundle);
    else if (id === "hide") hideApp(bundle);
    else if (id === "quit") quitApp(bundle);
    else if (id === "reveal") revealApp(bundle);
    else if (id === "close-tile" && props().tile) closeTile(props().tile.pid);
    else if (id === "tile" && state.tile) openTile(state.tile);
    else {
      const active = state.spaces.find((s) => s.is_active)?.index ?? 0;
      const { set, moves } = menuEffect(id, bundle, state, active);
      for (const [key, value] of Object.entries(set)) setSetting(key, value, "windows");
      for (const m of moves) moveWindowToSpace(m.id, m.to);
    }
    closeWindow();
  }

  render() {
    const t = theme();
    const p = props();
    const state = this.state();
    return v_flex()
      .w(p.width ?? 220)
      .p(PAD)
      .rounded(10)
      .bg(t.column)
      .border(1)
      .border_color(t.border)
      .children(
        menuItems(p, state).map((item) =>
          div()
            .id(item.id)
            .h(ROW)
            .px(10)
            .flex()
            .items_center()
            .gap(8)
            .rounded(6)
            .text_size(13)
            .text_color(t.fg)
            .hover((s) => s.bg(t.tile))
            .on_click((_e, cx) => {
              cx.stop_propagation();
              this.run(item, state);
            })
            .child(div().flex_1().min_w(0).truncate().child(item.title))
            .when(Boolean(item.detail), (el) => el.child(div().flex_none().text_size(11).text_color(t.muted).child(item.detail ?? "")))
            .when(Boolean(item.checked), (el) => el.child(svg("icons/check.svg").size(14).text_color(t.fg))),
        ),
      );
  }
}
