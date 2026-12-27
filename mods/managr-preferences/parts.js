// Small pieces Preferences' pages share, drawn from theme() tokens.
import { div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { typeset, badge } from "managr/ui";

// The chevron at the end of a row that opens a page.
export function chevron(t) {
  return svg("icons/chevron-right.svg").size(t.component.icon.smallSize).flex_none().text_color(t.dim);
}

// A row's leading mark for one of several to pick from: `check` in
// t.focus on the chosen one, the same room empty on the rest.
export function pick(t, chosen) {
  const size = t.component.icon.size;
  return chosen ? svg("icons/check.svg").size(size).flex_none().text_color(t.focus) : div().size(size).flex_none();
}

// An icon in a colour of its own (a warning's, say), as a row's icon.
export function tinted(t, icon, color) {
  return svg(`icons/${icon}.svg`).size(t.component.icon.size).flex_none().text_color(color);
}

// Elements side by side at the end of a row (a button, then a chevron).
export function ending(t, ...kids) {
  return h_flex().flex_none().items_center().gap(t.space["4"]).children(kids.filter(Boolean));
}

// A line of footnote text outside a group, lined up with rows' text.
export function footnote(t, text, color) {
  return typeset(div(), t.type.footnote).px(t.component.row.paddingX).text_color(color ?? t.muted).child(text);
}

// A theme's swatches: small squares in its colours, outlined.
export function swatchRow(t, colors) {
  const size = t.component.icon.smallSize;
  return h_flex()
    .flex_none()
    .gap(t.space["2"])
    .children(colors.map((c) => div().size(size).rounded(t.radius.xs).bg(c).border(t.component.line.width).border_color(t.border)));
}

// The quiet mark by a high-risk capability's title (a mod you added): in
// the warning role, never alert; red is for what wants you.
export function riskTag() {
  return badge("High risk", { kind: "warning" });
}
