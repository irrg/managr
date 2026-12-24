// Preferences and setup: Rail's Open Setup…, Preferences opened at New Mod
// with AI… (setup's Write a Mod with AI…), and window access "Only some
// apps" shown as a problem.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
import { statusLook } from "../mods/managr-preferences/prefs.js";

const fakes = (page = null) => {
  let left = page;
  return {
    modList: () => [{ name: "rail", title: "Rail", icon: "blocks", fixed: true, enabled: true, builtIn: true, yours: false, notes: [] }],
    modSettings: () => "{}",
    settingsChanged: () => 0,
    permissions: async () => ({ managr: [], helpers: [], unused: [] }),
    skillStatus: () => ({ state: "missing", path: "~/.claude/skills/managr/SKILL.md", why: null }),
    cliStatus: async () => null,
    // Taken once, as Managr's file is.
    preferencesPage: () => {
      const p = left;
      left = null;
      return p;
    },
  };
};

test("Rail's page has Open Setup…, which asks Managr to open it", async () => {
  const m = await mount("managr-preferences", { fakes: fakes() });
  assert.ok(m.render().find("open-setup"));
  await m.fire("open-setup", "click");
  assert.deepEqual(m.called("openSetup"), [[]]);
  m.unmount();
});

test("opened at the AI page, Preferences shows New Mod with AI…, once", async () => {
  const m = await mount("managr-preferences", { fakes: fakes("ai") });
  assert.equal(m.view.ai, true);
  assert.ok(m.render().find("ai-page"));
  // Back to a mod: a second later it stays there (the page was taken).
  await m.fire("mod-rail", "click");
  await m.advance(1000);
  assert.equal(m.view.ai, false);
  m.unmount();
});

test("only some apps reads as a problem", () => {
  assert.equal(statusLook("partial").tone, "bad");
});
