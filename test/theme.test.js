// theme()'s newer fields (decision 0036) reach a mod: roles, the type
// scale, the scales and component tokens, from Managr's own theme as the
// app resolves it (test/fixtures/theme.json, written by its Rust tests).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";

test("a mod reading the new theme fields gets Managr's values", async () => {
  const m = await mount("test/fixtures/theme-reader", { fakes: { theme: () => defaultTheme(true) } });
  assert.equal(m.render().find("row").text(), "managr .SystemUIFont #4f8ef7ff 8 6");
  m.unmount();
});

test("the old fields stay as they were, in light and dark", () => {
  const dark = defaultTheme(true);
  const light = defaultTheme(false);
  assert.equal(dark.dark, true);
  assert.equal(dark.rail, "#272524ff");
  assert.equal(dark.tile, "#ffffff2e");
  assert.equal(light.rail, "#edebe9ff");
  assert.equal(light.tile, "#00000029");
  for (const t of [dark, light]) {
    assert.equal(t.alert, "#e5484d");
    assert.equal(t.quiet, "#636366");
    assert.equal(t.onAlert, "#ffffff");
    assert.deepEqual(t.component.row, { height: 28, radius: 6, paddingX: 8, gap: 8 });
    assert.deepEqual(t.type.body, { size: 13, weight: 400 });
  }
});
