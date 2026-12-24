// theme-reader's sibling: draws the same tokens, for test/theme.test.js's
// scoped overrides (a theme's `mods` block names theme-reader, not this).
import { View, div } from "gpui-kit";
import { theme } from "managr";

export default class ThemeSibling extends View {
  init() {}

  render() {
    const t = theme();
    return div()
      .id("row")
      .min_h(t.component.row.height)
      .rounded(t.component.row.radius)
      .text_color(t.fg)
      .child(`${t.accent} ${t.component.row.height} ${t.radius.md}`);
  }
}
