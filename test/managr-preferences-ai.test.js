// Preferences › Mods › New Mod with AI…: the skill's and the command's
// buttons in each state, asking before replacing what isn't Managr's, and
// making a mod (its prompt on the clipboard).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
import { validModName, skillView, cliView } from "../mods/managr-preferences/prefs.js";

const SKILL_PATH = "~/.claude/skills/managr/SKILL.md";
const CLI = { path: "~/.local/bin/managr", program: "/Applications/Managr.app/Contents/MacOS/managr", rcFile: "~/.zshrc", line: 'export PATH="$HOME/.local/bin:$PATH"', onPath: true };

function fakes(over = {}) {
  const state = { skill: { state: "missing", path: SKILL_PATH, why: null }, cli: { ...CLI, state: "missing" }, ...over };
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
        return null;
      },
      installCli: (replace) => {
        if (state.cli.state === "elsewhere" && !replace) return "links elsewhere";
        state.cli = { ...state.cli, state: "current" };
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
  await m.fire("new-mod-ai", "click");
  return { m, state: f.state };
}

test("New Mod with AI… opens the page and offers both installs, nothing done until clicked", async () => {
  const { m } = await openAI();
  const tree = m.render();
  assert.ok(tree.find("ai-page"));
  assert.match(tree.find("skill-install").text(), /Install the Managr skill for Claude Code/);
  assert.match(tree.find("cli-install").text(), /Add managr to your shell/);
  assert.deepEqual(m.called("installSkill"), []);
  assert.deepEqual(m.called("installCli"), []);
  assert.match(tree.text(), /only gets the capabilities it declares/);
  assert.match(tree.text(), /Preferences › Permissions shows each one with its reason/);
  m.unmount();
});

test("installing the skill shows it installed and up to date", async () => {
  const { m } = await openAI();
  await m.fire("skill-install", "click");
  assert.deepEqual(m.called("installSkill"), [[false]]);
  const tree = m.render();
  assert.equal(tree.find("skill-install"), null);
  assert.match(tree.find("ai-skill").text(), /Installed and up to date/);
  m.unmount();
});

test("an older skill offers Update; a newer one is left alone", async () => {
  let { m } = await openAI({ skill: { state: "outdated", path: SKILL_PATH } });
  assert.match(m.render().find("skill-update").text(), /Update/);
  await m.fire("skill-update", "click");
  assert.deepEqual(m.called("installSkill"), [[false]]);
  m.unmount();
  ({ m } = await openAI({ skill: { state: "newer", path: SKILL_PATH } }));
  assert.deepEqual(m.render().find("ai-skill").findAll((e) => e.handlers.click).length, 0);
  m.unmount();
});

test("a SKILL.md that isn't Managr's is replaced only after asking", async () => {
  const { m } = await openAI({ skill: { state: "foreign", path: SKILL_PATH } });
  await m.fire("skill-install", "click");
  // Asked, not installed.
  assert.deepEqual(m.called("installSkill"), []);
  assert.match(m.render().find("ai-skill").text(), /isn't Managr's\. Replace it/);
  await m.fire("skill-cancel", "click");
  assert.deepEqual(m.called("installSkill"), []);
  assert.ok(m.render().find("skill-install"));
  await m.fire("skill-install", "click");
  await m.fire("skill-replace", "click");
  assert.deepEqual(m.called("installSkill"), [[true]]);
  m.unmount();
});

test("the command: added, then the PATH line when a new terminal won't find it", async () => {
  const { m, state } = await openAI({ cli: { ...CLI, state: "missing", onPath: false } });
  await m.fire("cli-install", "click");
  assert.deepEqual(m.called("installCli"), [[false]]);
  assert.equal(state.cli.state, "current");
  const tree = m.render();
  assert.match(tree.find("ai-cli").text(), /links to Managr/);
  assert.match(tree.find("ai-cli").text(), /isn't on your PATH yet\. Add this line to ~\/\.zshrc/);
  await m.fire("copy-path-line", "click");
  assert.equal(m.cx.clipboard, 'export PATH="$HOME/.local/bin:$PATH"');
  m.unmount();
});

test("a link elsewhere is replaced only after asking; a file of yours never", async () => {
  let { m } = await openAI({ cli: { ...CLI, state: "elsewhere", target: "/old/managr" } });
  assert.match(m.render().find("ai-cli").text(), /already points to another program \(\/old\/managr\)/);
  await m.fire("cli-install", "click");
  assert.deepEqual(m.called("installCli"), []);
  await m.fire("cli-replace", "click");
  assert.deepEqual(m.called("installCli"), [[true]]);
  m.unmount();
  ({ m } = await openAI({ cli: { ...CLI, state: "file" } }));
  assert.equal(m.render().find("cli-install"), null);
  assert.match(m.render().find("ai-cli").text(), /file of yours/);
  m.unmount();
});

test("Create makes the mod and copies its prompt; odd names and taken ones are refused", async () => {
  const { m } = await openAI();
  m.view.modName.set_value("Bad Name");
  await m.fire("new-mod-create", "click");
  assert.deepEqual(m.called("newMod"), []);
  assert.match(m.render().text(), /lowercase letters, digits and dashes/);
  m.view.modName.set_value("taken");
  await m.fire("new-mod-create", "click");
  assert.match(m.render().text(), /already something called taken/);
  assert.equal(m.cx.clipboard, undefined);
  m.view.modName.set_value("world-clock");
  await m.fire("new-mod-create", "click");
  assert.deepEqual(m.called("newMod").at(-1), ["world-clock"]);
  assert.equal(m.cx.clipboard, "prompt for /mods/world-clock");
  assert.match(m.render().find("new-mod-made").text(), /Made \/mods\/world-clock\. A starter prompt is on the clipboard/);
  await m.fire("new-mod-terminal", "click");
  assert.deepEqual(m.called("openInTerminal"), [["world-clock"]]);
  await m.fire("new-mod-finder", "click");
  assert.deepEqual(m.called("revealMod").at(-1), ["world-clock"]);
  m.unmount();
});

test("pressing return in the name field creates too", async () => {
  const { m } = await openAI();
  m.view.modName.set_value("clock");
  m.view.modName.emit("submit", m.cx);
  assert.deepEqual(m.called("newMod"), [["clock"]]);
  m.unmount();
});

test("mod names, and the rows' words", () => {
  for (const good of ["clock", "world-clock", "wifi2"]) assert.ok(validModName(good), good);
  for (const bad of ["", "Clock", "2x", "-a", "a-", "a--b", "a b", "a/b", "x".repeat(41)]) assert.ok(!validModName(bad), bad);
  assert.equal(skillView(null).text, "Looking…");
  assert.equal(skillView({ state: "blocked", why: "~/.claude/skills/managr is a link" }).tone, "alert");
  assert.equal(cliView({ ...CLI, state: "current", onPath: true }).pathHelp, null);
  assert.match(cliView({ ...CLI, state: "current", onPath: null }).pathHelp.text, /If a new terminal can't find managr/);
  assert.match(cliView({ ...CLI, state: "unavailable", why: "move it to Applications first" }).text, /move it to Applications first/);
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
