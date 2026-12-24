// The title bar mod (docs/design/2026-12-23/components.md §4): its bar, the
// close button in front, in the background and under the pointer, and the
// icon and title in the middle.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";

const t = defaultTheme();
const c = t.component;
const bar = () => mount("titlebar", { props: { place: "tile", size: "titlebar", width: 468, height: 36, title: "Wi-Fi", icon: "wifi" }, fakes: { hasIcon: () => true } });
// The window's focus, as `window.is_window_active()` answers.
const inFront = (yes) => {
  globalThis.window = { is_window_active: () => yes };
};
const circleOf = (root) => root.find("titlebar-close").kids[0];

test("the bar: barHeight, tile padding, surface, no line below", async () => {
  inFront(true);
  const m = await bar();
  const root = m.render();
  const el = root.find("titlebar");
  assert.equal(el.style("min_h"), c.tile.barHeight);
  assert.equal(el.style("px"), c.tile.padding);
  assert.equal(el.style("bg"), t.surface);
  assert.equal(el.style("border_b"), undefined);
  // The icon and the title, in the middle, space 3 apart, the title a headline.
  const middle = root.find("titlebar-drag");
  assert.equal(middle.style("gap"), t.space["3"]);
  const [icon, title] = middle.kids;
  assert.equal(icon.path, "icons/wifi.svg");
  assert.equal(icon.style("size"), c.icon.tileGlyph);
  assert.equal(title.text(), "Wi-Fi");
  assert.equal(title.style("text_size"), t.type.headline.size);
  assert.equal(title.style("text_color"), t.fg);
  m.unmount();
});

test("close: input in front, border behind, solid with an x under the pointer", async () => {
  inFront(true);
  const m = await bar();
  let circle = circleOf(m.render());
  assert.equal(circle.style("size"), c.tile.closeSize);
  assert.equal(circle.style("bg"), t.input);
  assert.equal(circle.kids.length, 0, "no x at rest");
  await m.fire("titlebar-close", "hover", true);
  circle = circleOf(m.render());
  assert.equal(circle.style("bg"), t.solid);
  assert.equal(circle.kids[0].path, "icons/x.svg");
  assert.equal(circle.kids[0].style("text_color"), t.onSolid);
  await m.fire("titlebar-close", "hover", false);
  inFront(false);
  await m.advance(250);
  const root = m.render();
  assert.equal(circleOf(root).style("bg"), t.border);
  assert.equal(root.find("titlebar-drag").kids[1].style("text_color"), t.dim);
  await m.fire("titlebar-close", "click");
  assert.equal(m.called("closeWindow").length, 1);
  m.unmount();
  delete globalThis.window;
});

test("over Preferences' sidebar, the sidebar's fill runs up under the bar", async () => {
  const m = await mount("titlebar", { props: { place: "tile", size: "titlebar", width: 980, height: 36, title: "Managr Preferences", sidebar: c.tile.sidebarWidth }, fakes: { hasIcon: () => true } });
  const strip = m.render().find("titlebar").kids[0];
  assert.equal(strip.style("bg"), t.rail);
  assert.equal(strip.style("w"), c.tile.sidebarWidth);
  assert.equal(strip.style("border_r"), c.line.width);
  m.unmount();
});
