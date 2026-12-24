// theme()'s fields (decision 0036, values from decision 0037) reach a mod:
// roles, the type scale, the scales and component tokens, from Managr's own
// theme as the app resolves it (test/fixtures/theme.json, written by its
// Rust tests).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme, scopedTheme } from "./harness.js";

test("a mod reading the theme's newer fields gets Managr's values", async () => {
  const m = await mount("test/fixtures/theme-reader", { fakes: { theme: () => defaultTheme(true) } });
  assert.equal(m.render().find("row").text(), "managr .SystemUIFont #1a6fe0ff 8 6");
  m.unmount();
});

test("the old fields are all there, in light and dark, in their old format", () => {
  const old = ["rail", "column", "fg", "muted", "dim", "border", "tile", "alert", "quiet", "onAlert"];
  for (const [t, dark] of [
    [defaultTheme(true), true],
    [defaultTheme(false), false],
  ]) {
    assert.equal(t.dark, dark);
    for (const k of old) {
      const short = ["alert", "quiet", "onAlert"].includes(k);
      assert.match(t[k], short ? /^#[0-9a-f]{6}$/ : /^#[0-9a-f]{8}$/, k);
    }
    // column stays, with surface's value.
    assert.equal(t.column, t.surface);
  }
});

test("Managr's values are the design's", () => {
  const dark = defaultTheme(true);
  const light = defaultTheme(false);
  assert.equal(dark.rail, "#242221ff");
  assert.equal(dark.tile, "#ffffff2e");
  assert.equal(light.rail, "#edebe9ff");
  assert.equal(light.tile, "#00000029");
  assert.equal(light.raised, "#ffffffff");
  assert.equal(light.hover, "#00000012");
  for (const t of [dark, light]) {
    assert.equal(t.alert, "#cf3339");
    assert.equal(t.quiet, "#78736c");
    assert.equal(t.onAlert, "#ffffff");
    assert.equal(t.accent, "#1a6fe0ff");
    assert.deepEqual(t.component.row, { height: 28, actionHeight: 36, tallHeight: 48, radius: 6, paddingX: 12, gap: 8 });
    assert.deepEqual(t.type.body, { size: 13, weight: 400 });
    assert.deepEqual(t.type.label, { size: 13, weight: 500 });
  }
});

test("a mod sees its own overrides from a theme's mods block, and a sibling doesn't", async () => {
  // As Managr gives theme() to each (test/fixtures/scoped-theme.json names
  // theme-reader only; app/src/theme.rs's tests resolve it).
  const reader = await mount("test/fixtures/theme-reader", { fakes: { theme: () => scopedTheme("theme-reader") } });
  const row = reader.render().find("row");
  assert.equal(row.text(), "scoped-theme .SystemUIFont #0b7d8aff 8 0");
  assert.equal(row.style("h"), 40);
  assert.equal(row.style("text_color"), "#ff3399ff");
  reader.unmount();
  const sibling = await mount("test/fixtures/theme-sibling", { fakes: { theme: () => scopedTheme("theme-sibling") } });
  const managr = defaultTheme(true);
  const r = sibling.render().find("row");
  assert.equal(r.text(), `${managr.accent} ${managr.component.row.height} ${managr.radius.md}`);
  assert.equal(r.style("text_color"), managr.fg);
  sibling.unmount();
  // Light keeps the theme's fg for theme-reader: only dark was given.
  assert.equal(scopedTheme("theme-reader", false).fg, defaultTheme(false).fg);
});
