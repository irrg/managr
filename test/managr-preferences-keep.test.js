// Preferences › Mods › Keep in Rail: a launchable mod's app (its tile's
// bundle id) kept in the rail as the app menu's Keep in Rail keeps a
// running app, and taken out again.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
import { railKeep, keptOf as prefsKeptOf, withKept as prefsWithKept } from "../mods/managr-preferences/prefs.js";
import { keepItem, keptSource, keptOf, withKept } from "../mods/apps/apps.js";

const APP = "dev.irrg.managr.tile.wifi";
const WIFI = { name: "wifi", title: "Wi-Fi", icon: "wifi", fixed: false, enabled: true, builtIn: true, yours: false, launch: true, app: APP, notes: [] };
const MUSIC = { name: "music", title: "Music", icon: "music", fixed: false, enabled: true, builtIn: true, yours: false, launch: false, app: "dev.irrg.managr.tile.music", notes: [] };

test("its copies of the apps mod's helpers agree with them", () => {
  const entries = [{ apps: ["a"] }, { running: true }, { mod: "apps", props: { apps: ["b"] } }, { mod: "apps" }, { items: ["trash"] }, { mod: "calendar" }, { name: "x" }, null, [1]];
  for (const e of entries) {
    assert.deepEqual(prefsKeptOf(e), keptOf(e), JSON.stringify(e));
    if (keptOf(e)) assert.deepEqual(prefsWithKept(e, ["z"]), withKept(e, ["z"]));
  }
});

test("Keep in Rail picks the section the app menu would, for a running app", () => {
  const cases = [
    // The default rail: the windows mod's pinned apps.
    [undefined, ["com.apple.finder"], 0],
    [[], [], 0],
    // The section that takes in running apps, in either form.
    [[{ apps: ["com.apple.finder"] }, { items: ["trash"] }, { apps: [], running: true }], [], 2],
    [[{ mod: "calendar" }, { mod: "apps", props: { apps: ["x.y"], running: true } }], [], 1],
  ];
  for (const [sections, pinned, at] of cases) {
    const got = railKeep(sections, pinned, APP);
    const menu = keepItem(keptSource(sections, pinned), at, "space", APP);
    assert.equal(got.id, "keep");
    assert.deepEqual(got.edit, menu.edit, JSON.stringify(sections));
  }
  // No section takes in running apps: the first apps section.
  const got = railKeep([{ items: ["trash"] }, { apps: ["a.b"] }, { apps: [] }], [], APP);
  assert.deepEqual(got.edit.value[1], { apps: ["a.b", APP] });
  // No apps section at all: nothing to offer.
  assert.equal(railKeep([{ items: ["trash"] }], [], APP), null);
});

test("once kept, it's Remove from Rail, from the section that keeps it", () => {
  const sections = [{ apps: ["com.apple.finder", APP] }, { apps: [], running: true }];
  const got = railKeep(sections, [], APP);
  assert.equal(got.id, "remove");
  assert.deepEqual(got.edit, keepItem(keptSource(sections, []), 0, "kept", APP).edit);
  assert.deepEqual(got.edit.value[0], { apps: ["com.apple.finder"] });
  // A pattern doesn't count as keeping it: Keep adds the id itself.
  assert.equal(railKeep([{ apps: ["dev.irrg.managr.tile.*"], running: true }], [], APP).id, "keep");
});

async function open(mods, settings) {
  const m = await mount("managr-preferences", {
    settings,
    fakes: {
      modList: () => mods,
      modSettings: () => "{}",
      settingsChanged: () => 0,
      permissions: async () => ({ managr: [], helpers: [], unused: [] }),
    },
  });
  await m.fire("page-mods", "click");
  await m.fire(`mod-${mods[0].name}`, "click");
  return m;
}

test("Preferences offers Keep in Rail for a launchable mod that's on, and writes the rail", async () => {
  const m = await open([WIFI, MUSIC], { rail: { sections: [{ apps: ["com.apple.finder"], running: true }, { items: ["trash"] }] } });
  assert.match(m.render().find("keep-mod").text(), /Keep in Rail/);
  await m.fire("keep-mod", "click");
  assert.deepEqual(m.called("setSetting"), [["sections", [{ apps: ["com.apple.finder", APP], running: true }, { items: ["trash"] }], "rail"]]);
  // Now kept: the same button takes it out.
  assert.match(m.render().find("keep-mod").text(), /Remove from Rail/);
  await m.fire("keep-mod", "click");
  assert.deepEqual(m.called("setSetting")[1], ["sections", [{ apps: ["com.apple.finder"], running: true }, { items: ["trash"] }], "rail"]);
  // Not for a mod that doesn't launch.
  await m.fire("back", "click");
  await m.fire("mod-music", "click");
  assert.equal(m.render().find("keep-mod"), null);
  m.unmount();
});

test("without sections it keeps the app in the default rail's pinned apps; not while the mod is off", async () => {
  let m = await open([WIFI], { windows: { pinned: ["com.apple.finder"] } });
  await m.fire("keep-mod", "click");
  assert.deepEqual(m.called("setSetting"), [["pinned", ["com.apple.finder", APP], "windows"]]);
  m.unmount();
  m = await open([{ ...WIFI, enabled: false }], {});
  assert.equal(m.render().find("keep-mod"), null);
  m.unmount();
});
