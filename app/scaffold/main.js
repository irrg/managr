// {{title}}: a new Managr mod, made by Preferences › Mods › New Mod with AI.
// The guide is AGENTS.md in ~/.config/managr; run `managr check` on this
// folder after every edit.
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { theme, props } from "managr";
import { typeset } from "managr/ui";

export default class Mod extends View {
  init(_props, _cx) {}

  render() {
    // Colours, sizes and type only from theme(), so light, dark and every
    // theme work.
    const t = theme();
    const c = t.component;
    const p = props();
    return v_flex()
      .p(p.place === "rail" ? t.space["2"] : c.tile.padding)
      .gap(t.space["2"])
      .font_family(t.font)
      .child(typeset(div(), t.type.headline).text_color(t.fg).child("{{title}}"))
      .child(typeset(div(), t.type.footnote).text_color(t.muted).child("A new mod. Describe what it should do to your coding agent."));
  }
}
