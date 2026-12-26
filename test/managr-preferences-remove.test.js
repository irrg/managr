// Preferences › Mods › Remove: only for mods you made, asked once, then the
// mod is gone from the list.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
import { canRemove } from "../mods/managr-preferences/prefs.js";

const RAIL = { name: "rail", title: "Rail", icon: "blocks", fixed: true, enabled: true, builtIn: true, yours: false, notes: [] };
const CLOCK = { name: "world-clock", title: "World Clock", icon: "clock", fixed: false, enabled: true, builtIn: false, yours: true, notes: ["Yours"] };
const MUSIC = { name: "music", title: "Music", icon: "music", fixed: false, enabled: true, builtIn: true, yours: true, notes: ["Your copy"] };

async function open(name, { refuse = null } = {}) {
  const state = { mods: [RAIL, CLOCK, MUSIC] };
  const m = await mount("managr-preferences", {
    fakes: {
      modList: () => state.mods,
      modSettings: () => "{}",
      settingsChanged: () => 0,
      permissions: async () => ({ managr: [], helpers: [], unused: [] }),
      removeMod: (n) => {
        if (refuse) return refuse;
        state.mods = state.mods.filter((x) => x.name !== n);
        return null;
      },
    },
  });
  await m.fire("page-mods", "click");
  await m.fire(`mod-${name}`, "click");
  return { m, state };
}

test("Remove is offered for mods you made, not copies or Managr's own", async () => {
  assert.equal(canRemove(CLOCK), true);
  assert.equal(canRemove(MUSIC), false);
  assert.equal(canRemove(RAIL), false);
  assert.equal(canRemove(null), false);
  let { m } = await open("world-clock");
  assert.match(m.render().find("remove-mod").text(), /Remove/);
  assert.equal(m.render().find("drop-mod"), null);
  m.unmount();
  ({ m } = await open("music"));
  assert.equal(m.render().find("remove-mod"), null);
  assert.ok(m.render().find("drop-mod"));
  m.unmount();
});

test("Remove asks first; Cancel leaves the mod alone", async () => {
  const { m } = await open("world-clock");
  await m.fire("remove-mod", "click");
  const tree = m.render();
  assert.match(tree.find("remove-confirm").text(), /Move world-clock to the Trash\?/);
  assert.equal(tree.find("remove-mod"), null);
  assert.deepEqual(m.called("removeMod"), []);
  await m.fire("remove-cancel", "click");
  assert.equal(m.render().find("remove-confirm"), null);
  assert.ok(m.render().find("remove-mod"));
  assert.deepEqual(m.called("removeMod"), []);
  m.unmount();
});

test("confirming (Move to Trash is destructive: a second click) moves it to the Trash and goes back to the list", async () => {
  const { m } = await open("world-clock");
  await m.fire("remove-mod", "click");
  await m.fireArmed("remove-ok", "click");
  // The first click only names the act.
  assert.deepEqual(m.called("removeMod"), []);
  assert.match(m.render().find("remove-ok").text(), /Remove Mod/);
  await m.fireArmed("remove-ok", "click");
  assert.deepEqual(m.called("removeMod"), [["world-clock"]]);
  assert.equal(m.view.page, "mods");
  const tree = m.render();
  assert.equal(tree.find("mod-world-clock"), null);
  assert.equal(tree.find("remove-confirm"), null);
  assert.ok(tree.find("mod-music"));
  m.unmount();
});

test("a refusal is shown and the mod stays", async () => {
  const { m } = await open("world-clock", { refuse: "cannot move world-clock to the Trash: no Trash" });
  await m.fire("remove-mod", "click");
  await m.fireArmed("remove-ok", "click");
  await m.fireArmed("remove-ok", "click");
  assert.equal(m.view.page, "mod");
  const tree = m.render();
  assert.match(tree.text(), /cannot move world-clock to the Trash/);
  m.unmount();
});
