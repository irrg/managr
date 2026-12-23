// Preferences › Mods says when the theme you picked can't be used.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";

const RAIL = { name: "rail", title: "Rail", icon: "blocks", fixed: true, enabled: true, builtIn: true, yours: false, notes: [] };

async function open(problem) {
  return mount("managr-preferences", {
    fakes: {
      modList: () => [RAIL],
      modSettings: () => "{}",
      settingsChanged: () => 0,
      permissions: async () => ({ managr: [], helpers: [], unused: [] }),
      themeProblem: () => problem,
    },
  });
}

test("a theme that can't be used is shown, with why", async () => {
  const why = 'Theme "ocean" can\'t be used, so Managr uses its own: semantic.fg: "blue" isn\'t a colour. See themes/ocean.error';
  const m = await open(why);
  assert.equal(m.render().find("theme-problem").text(), why);
  m.unmount();
});

test("nothing is shown while the theme is fine", async () => {
  const m = await open(null);
  assert.equal(m.render().find("theme-problem"), null);
  m.unmount();
});
