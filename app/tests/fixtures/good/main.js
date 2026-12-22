// A mod that passes `managr check`, and calls verbs that act on the world
// so the check can show they do nothing there.
import { View, div } from "gpui-kit";
import { theme, settings, checking, appleScript, raiseWindow, openSurface, setSetting, request } from "managr";

export default class Good extends View {
  init(_props, cx) {
    // Each warns and does nothing during a check.
    raiseWindow(1);
    openSurface("good", {});
    setSetting("label", "changed");
    request("spaces", "switch", { index: 1 });
    cx.spawn(async (cx) => {
      await appleScript('tell application id "com.apple.Music" to get name');
      cx.notify();
    });
  }

  render() {
    const t = theme();
    return div().text_color(t.fg).child(`${settings().label} checking=${checking()}`);
  }
}
