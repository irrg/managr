// {{title}}: a new Managr mod, made by Preferences › Mods › New Mod with AI.
// The guide is AGENTS.md in ~/.config/managr; run `managr check` on this
// folder after every edit.
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props } from "managr";

export default class Mod extends View {
  init(_props, _cx) {}

  render() {
    // Colours only from theme(), so light and dark both work.
    const t = theme();
    const p = props();
    return v_flex()
      .p(p.place === "rail" ? 4 : 24)
      .gap(4)
      .child(div().text_size(13).font_weight(600).text_color(t.fg).child("{{title}}"))
      .child(div().text_size(12).text_color(t.muted).child("A new mod. Describe what it should do to your coding agent."));
  }
}
