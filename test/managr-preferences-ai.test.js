// Preferences › Write Mods with AI: the skill's and the command's buttons
// in each state, asking before replacing what isn't Managr's, and making a
// mod from what it should do (its prompt on the clipboard).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
const { GUARD_MS } = await import("../app/ui/ui.js");
import { validModName, skillView, cliView, ideaName, promptWithIdea } from "../mods/managr-preferences/prefs.js";

const SKILL_PATH = "~/.claude/skills/managr/SKILL.md";
const CLI = { path: "~/.local/bin/managr", program: "/Applications/Managr.app/Contents/MacOS/managr", rcFile: "~/.zshrc", line: 'export PATH="$HOME/.local/bin:$PATH"', onPath: true };

function fakes(over = {}) {
  const state = { skill: { state: "missing", path: SKILL_PATH, why: null }, cli: { ...CLI, state: "missing" }, shots: false, ...over };
  return {
    state,
    fakes: {
      modList: () => [{ name: "rail", title: "Rail", icon: "blocks", fixed: true, enabled: true, builtIn: true, yours: false, notes: [] }],
      modSettings: () => "{}",
      settingsChanged: () => 0,
      permissions: async () => ({ managr: [], helpers: [], unused: [] }),
      skillStatus: () => state.skill,
      cliStatus: async () => state.cli,
      installSkill: (replace) => {
        if (state.skill.state === "foreign" && !replace) return "not Managr's";
        state.skill = { ...state.skill, state: "current" };
        state.shots = true;
        return null;
      },
      installCli: (replace) => {
        if (state.cli.state === "elsewhere" && !replace) return "links elsewhere";
        state.cli = { ...state.cli, state: "current" };
        state.shots = true;
        return null;
      },
      shotsAllowed: () => state.shots,
      setShotsAllowed: (on) => {
        state.shots = on;
        return null;
      },
      newMod: (name) => (name === "taken" ? { error: "There's already something called taken in the mods folder: pick another name." } : { name, path: `/mods/${name}`, prompt: `prompt for /mods/${name}` }),
      ...over.fakes,
    },
  };
}

async function openAI(over) {
  const f = fakes(over);
  const m = await mount("managr-preferences", { fakes: f.fakes });
  await m.advance(GUARD_MS);
  await m.fire("page-ai", "click");
  return { m, state: f.state };
}

test("Write Mods with AI offers both installs, nothing done until clicked; New Mod is the one primary", async () => {
  const { m } = await openAI();
  const tree = m.render();
  assert.equal(m.view.page, "ai");
  assert.match(tree.find("page-head").text(), /Write Mods with AI.*Describe a mod and your coding agent writes it\./);
  assert.equal(tree.find("skill-install").text(), "Install");
  assert.equal(tree.find("cli-install").text(), "Add Command");
  assert.deepEqual(m.called("installSkill"), []);
  assert.deepEqual(m.called("installCli"), []);
  const primaries = tree.findAll((e) => e.idOf?.endsWith("-face") && e.style("bg") === m.fake.theme().accent);
  assert.deepEqual(primaries.map((e) => e.idOf), ["new-mod-create-face"]);
  m.unmount();
});

test("pictures: off until switched on, the switch guarded and saying what agents see; installing turns it on", async () => {
  const { m, state } = await openAI();
  let tree = m.render();
  const sw = () => m.render().find("allow-shots");
  assert.match(tree.find("ai-shots").text(), /Let agents take pictures.*managr shot sees what Managr shows: events, tab titles/);
  assert.match(tree.text(), /Installing the skill or the command turns pictures on/);
  // Guarded: drawn as disabled a moment, then off.
  assert.equal(sw().kids[0].style("bg"), m.fake.theme().control);
  await m.advance(GUARD_MS);
  assert.equal(sw().kids[0].style("bg"), m.fake.theme().input);
  await m.fireArmed("allow-shots", "click");
  assert.deepEqual(m.called("setShotsAllowed"), [[true]]);
  assert.equal(sw().kids[0].style("bg"), m.fake.theme().accent);
  await m.fireArmed("allow-shots", "click");
  assert.deepEqual(m.called("setShotsAllowed").at(-1), [false]);
  assert.equal(state.shots, false);
  // Installing the command (or the skill) turns it on: Managr does, and
  // the page shows it.
  await m.fireArmed("cli-install", "click");
  await m.advance(0);
  assert.equal(state.shots, true);
  assert.equal(sw().kids[0].style("bg"), m.fake.theme().accent);
  m.unmount();
});

test("run from a disk image, a temporary copy or a download: the command says to move Managr, and offers nothing to click", async () => {
  const cases = {
    diskImage: "Managr is running from its disk image, which goes away when it's ejected. Move Managr to Applications, then open it from there.",
    translocated: "macOS is running a temporary copy of Managr, because it was opened where it was downloaded. Move Managr to Applications, then open it from there.",
    quarantined: "This copy of Managr is still marked as downloaded, and it isn't in Applications. Move Managr to Applications, then open it from there.",
  };
  for (const [placement, why] of Object.entries(cases)) {
    const { m } = await openAI({ cli: { ...CLI, state: "unavailable", placement, why } });
    await m.advance(0);
    const tree = m.render();
    assert.equal(tree.find("cli-install"), null, placement);
    assert.ok(tree.text().includes(`Not yet: ${why}`), placement);
    assert.deepEqual(m.called("installCli"), []);
    m.unmount();
  }
});

test("New Mod with AI… on the Mods page leads here", async () => {
  const f = fakes();
  const m = await mount("managr-preferences", { fakes: f.fakes });
  await m.fire("page-mods", "click");
  await m.fire("new-mod-ai", "click");
  assert.equal(m.view.page, "ai");
  m.unmount();
});

test("installing the skill shows it installed", async () => {
  const { m } = await openAI();
  await m.fireArmed("skill-install", "click");
  assert.deepEqual(m.called("installSkill"), [[false]]);
  const tree = m.render();
  assert.equal(tree.find("skill-install"), null);
  assert.match(tree.find("ai-skill").text(), /Installed/);
  m.unmount();
});

test("an older skill offers Update; a newer one is left alone", async () => {
  let { m } = await openAI({ skill: { state: "outdated", path: SKILL_PATH } });
  assert.match(m.render().find("skill-update").text(), /Update/);
  assert.match(m.render().text(), /this Managr has a newer one/);
  await m.fireArmed("skill-update", "click");
  assert.deepEqual(m.called("installSkill"), [[false]]);
  m.unmount();
  ({ m } = await openAI({ skill: { state: "newer", path: SKILL_PATH } }));
  assert.deepEqual(m.render().find("ai-skill").findAll((e) => e.handlers.click).length, 0);
  m.unmount();
});

test("a SKILL.md that isn't Managr's is replaced only after asking", async () => {
  const { m } = await openAI({ skill: { state: "foreign", path: SKILL_PATH } });
  await m.fireArmed("skill-install", "click");
  // Asked, not installed.
  assert.deepEqual(m.called("installSkill"), []);
  assert.match(m.render().text(), /isn't Managr's\. Replace it/);
  await m.fireArmed("skill-cancel", "click");
  assert.deepEqual(m.called("installSkill"), []);
  assert.ok(m.render().find("skill-install"));
  await m.fireArmed("skill-install", "click");
  await m.fireArmed("skill-replace", "click");
  assert.deepEqual(m.called("installSkill"), [[true]]);
  m.unmount();
});

test("the command: added, then the PATH line when a new terminal won't find it", async () => {
  const { m, state } = await openAI({ cli: { ...CLI, state: "missing", onPath: false } });
  await m.fireArmed("cli-install", "click");
  assert.deepEqual(m.called("installCli"), [[false]]);
  assert.equal(state.cli.state, "current");
  const tree = m.render();
  assert.match(tree.find("ai-cli").text(), /Added/);
  assert.match(tree.text(), /isn't on your PATH yet\. Add this line to ~\/\.zshrc/);
  await m.fire("copy-path-line", "click");
  assert.equal(m.cx.clipboard, 'export PATH="$HOME/.local/bin:$PATH"');
  m.unmount();
});

test("a link elsewhere is replaced only after asking; a file of yours never", async () => {
  let { m } = await openAI({ cli: { ...CLI, state: "elsewhere", target: "/old/managr" } });
  assert.match(m.render().text(), /already points to another program \(\/old\/managr\)/);
  await m.fireArmed("cli-install", "click");
  assert.deepEqual(m.called("installCli"), []);
  await m.fireArmed("cli-replace", "click");
  assert.deepEqual(m.called("installCli"), [[true]]);
  m.unmount();
  ({ m } = await openAI({ cli: { ...CLI, state: "file" } }));
  assert.equal(m.render().find("cli-install"), null);
  assert.match(m.render().text(), /file of yours/);
  m.unmount();
});

test("New Mod names the mod from what it should do, takes the next free name, and copies the prompt with the idea", async () => {
  const { m } = await openAI({ fakes: { newMod: (name) => (name === "build-took" ? { error: "There's already something called build-took in the mods folder: pick another name." } : { name, path: `/mods/${name}`, prompt: `prompt for /mods/${name}` }) } });
  await m.fire("new-mod-create", "click");
  assert.deepEqual(m.called("newMod"), []);
  assert.match(m.render().text(), /Say what it should do/);
  m.view.idea.set_value("Show how long my last build took");
  await m.fire("new-mod-create", "click");
  assert.deepEqual(m.called("newMod"), [["build-took"], ["build-took-2"]]);
  assert.equal(m.cx.clipboard, "prompt for /mods/build-took-2\n\nWhat it should do: Show how long my last build took");
  assert.match(m.render().find("new-mod-made").text(), /Made build-took-2.*\/mods\/build-took-2\. The prompt is on the clipboard/);
  await m.fire("new-mod-terminal", "click");
  assert.deepEqual(m.called("openInTerminal"), [["build-took-2"]]);
  await m.fire("new-mod-finder", "click");
  assert.deepEqual(m.called("revealMod").at(-1), ["build-took-2"]);
  m.unmount();
});

test("another refusal is shown, and nothing is copied", async () => {
  const { m } = await openAI({ fakes: { newMod: () => ({ error: "That's a built-in mod's name." }) } });
  m.view.idea.set_value("calendar");
  await m.fire("new-mod-create", "click");
  assert.equal(m.called("newMod").length, 1);
  assert.match(m.render().text(), /built-in mod's name/);
  assert.equal(m.cx.clipboard, undefined);
  m.unmount();
});

test("pressing return in the field creates too", async () => {
  const { m } = await openAI();
  m.view.idea.set_value("world clock");
  m.view.idea.emit("submit", m.cx);
  assert.deepEqual(m.called("newMod"), [["world-clock"]]);
  m.unmount();
});

test("a mod's name from what it should do", () => {
  assert.equal(ideaName("Show how long my last build took"), "build-took");
  assert.equal(ideaName("World clock for Tokyo and Paris"), "world-clock-tokyo");
  assert.equal(ideaName("2 timers"), "timers");
  assert.equal(ideaName("!!!"), "my-mod");
  assert.equal(ideaName("Ünïcode wëather"), "unicode-weather");
  for (const s of ["a", "Show the extraordinarily-long-winded thing please"]) assert.ok(validModName(ideaName(s)), s);
  assert.equal(promptWithIdea("p", "  "), "p");
});

test("mod names, and the rows' words", () => {
  for (const good of ["clock", "world-clock", "wifi2"]) assert.ok(validModName(good), good);
  for (const bad of ["", "Clock", "2x", "-a", "a-", "a--b", "a b", "a/b", "x".repeat(41)]) assert.ok(!validModName(bad), bad);
  assert.equal(skillView(null).text, "Looking…");
  assert.equal(skillView({ state: "blocked", why: "~/.claude/skills/managr is a link" }).tone, "alert");
  assert.equal(cliView({ ...CLI, state: "current", onPath: true }).pathHelp, null);
  assert.match(cliView({ ...CLI, state: "current", onPath: null }).pathHelp.text, /If a new terminal can't find managr/);
  assert.match(cliView({ ...CLI, state: "unavailable", why: "move it to Applications first" }).text, /move it to Applications first/);
  const dmg = cliView({ ...CLI, state: "unavailable", placement: "diskImage", why: "On its disk image. Move Managr to Applications, then open it from there." });
  assert.equal(dmg.text, "Not yet: On its disk image. Move Managr to Applications, then open it from there.");
  assert.equal(dmg.tone, "alert");
  assert.deepEqual(dmg.buttons, []);
});

test("a link to an older copy of Managr is updated without asking, and nothing is shown as an alert", () => {
  const stale = cliView({ ...CLI, state: "stale", target: "/x/Tiles/managr-preferences.app/Contents/MacOS/managr" });
  assert.match(stale.text, /older copy of Managr/);
  assert.deepEqual(stale.buttons.map((b) => [b.label, b.action]), [["Update", "install"]]);
  assert.notEqual(stale.tone, "alert");
  const asking = cliView({ ...CLI, state: "elsewhere", target: "/opt/other/managr" }, "cli");
  assert.notEqual(asking.tone, "alert");
  assert.doesNotMatch(asking.text, /Replace the link/);
});
