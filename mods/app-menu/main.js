// App menu: an app's right-click menu as a pop-up surface, drawn and run
// entirely here (its items: menu.js). The apps mod
// opens it with openSurface(), passing the app (or the rail, its section
// menu: `section`, Add Section and Remove Section, no app), where the menu sits (`at`)
// and which end stays put as it fits its rows (`fit`); it acts on the app
// and closes itself, or closes on a press anywhere outside it.
import { View } from "gpui-kit";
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
  windows,
  raiseWindow,
  request,
  setSetting,
  route,
  openTile,
  closeTile,
  shared,
  share,
} from "managr";
import { row } from "managr/ui";
import { menuItems, menuEffect, sectionEffect, outside, menuRect, spacesFrom, SPACE_KEY } from "./menu.js";

// Closes this window, and the row it lit stops being lit.
function closeWindow() {
  if (props().bundle && shared("lit") === props().bundle) share("lit", null);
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

  // What the menu works from: the spaces provider's spaces (none without
  // one) and Managr's own window reader.
  state() {
    // Its own mod (Music, Calendar) can be a tile; the window picture can't.
    const own = route(props().bundle, "popover");
    return {
      spaces: spacesFrom(shared(SPACE_KEY)),
      tile: own && own !== "window" ? own : null,
      windows: windows() ?? [],
    };
  }

  run(item, state) {
    const { bundle } = props();
    const id = item.id;
    if (props().section) {
      const edit = sectionEffect(id, props().section);
      if (id === "open-window" && props().section.open) openTile(props().section.open);
      else if (edit) setSetting(edit.key, edit.value, edit.block);
    } else if (item.window && item.space == null) raiseWindow(item.window.id);
    // Through the spaces provider, which shows its space first.
    else if (item.window) request("spaces", "focus", { window: item.window.id });
    else if (id === "open") activateApp(bundle);
    else if (id === "hide") hideApp(bundle);
    else if (id === "quit") quitApp(bundle);
    else if (id === "reveal") revealApp(bundle);
    else if (id === "close-tile" && props().tile) closeTile(props().tile.pid);
    else if (id === "tile" && state.tile) openTile(state.tile);
    else {
      const edit = menuEffect(id, props().keep);
      if (edit) setSetting(edit.key, edit.value, edit.block);
    }
    closeWindow();
  }

  render() {
    const t = theme();
    const c = t.component;
    const p = props();
    // The rail's section menu has no app to look up.
    const state = p.section ? { spaces: [], tile: null, windows: [] } : this.state();
    return v_flex()
      .w(p.width ?? c.menu.width)
      .p(c.menu.padding)
      .rounded(c.menu.radius)
      .bg(t.surface)
      .border(c.line.width)
      .border_color(t.border)
      .font_family(t.font)
      .children(
        menuItems(p, state).map((item) =>
          row(item.title, item.detail ?? null, {
            id: item.id,
            onClick: (_e, cx) => {
              cx.stop_propagation();
              this.run(item, state);
            },
          }),
        ),
      );
  }
}
