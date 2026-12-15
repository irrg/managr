// Edge menu (throwaway): a right-click menu as a pop-up surface, drawn and
// run entirely here. The edge demo opens it with openSurface(), passing the
// app and where the menu sits; it acts on the app and closes itself, or
// closes on a press anywhere outside it. It can move the app's windows to
// another space.
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props, pointer, closeWindow, activateApp, hideApp, quitApp, spaces, moveWindowToSpace } from "managr";
import { menuItems, windowsOf, outside, ROW, PAD } from "./menu.js";

export default class EdgeMenu extends View {
  init(_props, cx) {
    // A press outside: polled, as the pointer is anywhere on screen. The
    // press that opened the menu is let go of first.
    this.armed = false;
    cx.timer.every(50, () => {
      const p = pointer();
      if (!p.buttons) this.armed = true;
      else if (this.armed && props().frame && outside(props().frame, p)) closeWindow();
    });
  }

  run(id) {
    const { bundle } = props();
    if (id === "show") activateApp(bundle);
    if (id === "hide") hideApp(bundle);
    if (id === "quit") quitApp(bundle);
    if (id.startsWith("move:")) {
      const to = Number(id.slice(5));
      for (const w of windowsOf(bundle, spaces() ?? [])) moveWindowToSpace(w, to);
    }
    closeWindow();
  }

  render() {
    const t = theme();
    const p = props();
    return v_flex()
      .size_full()
      .p(PAD)
      .rounded(10)
      .bg(t.column)
      .border(1)
      .border_color(t.border)
      .child(div().h(0))
      .children(
        menuItems(p, spaces() ?? []).map((item) =>
          div()
            .id(item.id)
            .h(ROW)
            .px(10)
            .flex()
            .items_center()
            .rounded(6)
            .text_size(13)
            .text_color(t.fg)
            .hover((s) => s.bg(t.tile))
            .on_click((_e, cx) => {
              cx.stop_propagation();
              this.run(item.id);
            })
            .child(item.title),
        ),
      );
  }
}
