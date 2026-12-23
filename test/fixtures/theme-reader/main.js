// A mod that draws with the theme's newer fields (roles, type, tokens),
// for test/theme.test.js.
import { View, div } from "gpui-kit";
import { theme } from "managr";

export default class ThemeReader extends View {
  init() {}

  render() {
    const t = theme();
    const row = t.component.row;
    return div()
      .id("row")
      .h(row.height)
      .px(row.paddingX)
      .gap(row.gap)
      .rounded(row.radius)
      .bg(t.surface)
      .text_size(t.type.body.size)
      .font_weight(t.type.body.weight)
      .text_color(t.fg)
      .hover((s) => s.bg(t.hover))
      .child(`${t.name} ${t.font} ${t.accent} ${t.space["4"]} ${t.radius.md}`);
  }
}
