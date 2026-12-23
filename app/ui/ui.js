// managr/ui: optional building blocks for mods, drawn from theme() tokens.
//
// Early (MAN-27): the set and its API will change once the design work
// lands. Managr writes this file, unchanged, into a mod's folder as
// `managr/ui.js` whenever one of the mod's files imports "managr/ui"
// (herdr's runtime resolves that bare name to `<mod>/managr/ui.js`): into
// your mods on load and in `managr check`, into the built-ins when the app
// is built. Don't edit the copy: Managr rewrites it.
import { div } from "gpui-kit";
import { theme } from "managr";

/** One line of a menu or popover: a label on the left, a value on the right. */
export function row(label, value) {
  const t = theme();
  const r = t.component.row;
  return div()
    .flex()
    .items_center()
    .justify_between()
    .gap(r.gap)
    .h(r.height)
    .px(r.paddingX)
    .rounded(r.radius)
    .text_size(t.type.body.size)
    .text_color(t.fg)
    .hover((s) => s.bg(t.hover))
    .child(String(label))
    .child(div().text_color(t.muted).child(value == null ? "" : String(value)));
}

/** A popover's card: its fill, radius and padding. */
export function card(...children) {
  const t = theme();
  const c = t.component.card;
  return div()
    .flex()
    .flex_col()
    .w(c.width)
    .px(c.paddingX)
    .py(c.paddingY)
    .rounded(c.radius)
    .bg(t.surface)
    .children(children);
}
