// Preferences › Theme: the themes as rows with swatches and the one in use
// checked, picking one writes managr.theme, the contrast warning (worked
// out in contrast.js, tested here on its own), Duplicate Theme and Show in
// Finder, and a theme that can't be used.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { mount, defaultTheme } from "./harness.js";
import { contrast, hardPairs, contrastWarning, ratioWords, parseColour, PAIRS, TEXT, SHAPE } from "../mods/managr-preferences/contrast.js";
import { swatches, themeTitle } from "../mods/managr-preferences/prefs.js";

const light = defaultTheme(false);
const dark = defaultTheme(true);
const colours = (o) => Object.fromEntries(Object.entries(o).filter(([, v]) => typeof v === "string" && v.startsWith("#")));
// Loud, as Managr lays it over its own (a partial theme: one value for
// both appearances).
const loudFile = JSON.parse(readFileSync(new URL("../app/theme/loud.json", import.meta.url), "utf8").replace(/^\s*\/\/.*$/gm, ""));
const LOUD = { light: { ...colours(light), ...loudFile.semantic }, dark: { ...colours(dark), ...loudFile.semantic } };
const MANAGR = { light: colours(light), dark: colours(dark) };

function list(current = "managr") {
  return [
    { name: "managr", description: "Managr's own look.", file: null, builtIn: true, current: current === "managr", error: null, ...MANAGR },
    { name: "loud", description: "Magenta.", file: null, builtIn: true, current: current === "loud", error: null, ...LOUD },
    { name: "ocean", description: null, file: "themes/ocean.json", builtIn: false, current: current === "ocean", error: null, ...MANAGR },
    { name: "broken", description: null, file: "themes/broken.json", builtIn: false, current: false, error: 'semantic.fg: "blue" isn\'t a colour' },
  ];
}

async function open({ current = "managr", problem = null, duplicate = { name: "managr-copy" } } = {}) {
  const state = { current };
  const m = await mount("managr-preferences", {
    props: { page: "theme" },
    fakes: {
      modList: () => [],
      modSettings: () => "{}",
      settingsChanged: () => 0,
      permissions: async () => ({ managr: [], helpers: [], unused: [] }),
      themes: () => list(state.current),
      setTheme: (name) => {
        state.current = name;
        return null;
      },
      duplicateTheme: () => {
        if (duplicate.name) state.current = duplicate.name;
        return duplicate;
      },
      themeProblem: () => problem,
    },
  });
  return Object.assign(m, { current: () => state.current });
}

test("themes are rows: the one in use checked, swatches in this appearance, yours by file", async () => {
  const m = await open();
  const tree = m.render();
  assert.deepEqual(tree.ids().filter((i) => i.startsWith("theme-") && i !== "theme-note" && i !== "theme-problem"), ["theme-managr", "theme-loud", "theme-ocean", "theme-broken"]);
  const managr = tree.find("theme-managr");
  assert.equal(managr.kids[0].path, "icons/check.svg");
  assert.equal(managr.kids[0].style("text_color"), dark.focus);
  // The one in use isn't clicked again.
  assert.equal(managr.handlers.click, undefined);
  assert.equal(tree.find("theme-loud").kids[0].kind, "div");
  assert.match(tree.find("theme-ocean").text(), /themes\/ocean\.json/);
  assert.match(tree.find("theme-broken").text(), /isn't a colour/);
  // Swatches: the rail, the window, text and the accent (dark: the harness's).
  const sw = managr.kids.at(-1).kids.map((k) => k.style("bg"));
  assert.deepEqual(sw, [dark.rail, dark.surface, dark.fg, dark.accent]);
  assert.deepEqual(swatches(LOUD, false), ["#ffff00", "#ff00ff", "#000000", "#00ff00"]);
  assert.equal(themeTitle("my-blue"), "My blue");
  m.unmount();
});

test("clicking a theme writes managr.theme, and the check moves", async () => {
  const m = await open();
  await m.fire("theme-loud", "click");
  assert.deepEqual(m.called("setTheme"), [["loud"]]);
  assert.equal(m.render().find("theme-loud").kids[0].path, "icons/check.svg");
  await m.fire("theme-managr", "click");
  assert.deepEqual(m.called("setTheme").at(-1), ["managr"]);
  m.unmount();
});

test("the theme in use with hard pairs gets the warning row, as the design words it", async () => {
  let m = await open({ current: "managr" });
  assert.equal(m.render().find("contrast-warning"), null);
  m.unmount();
  m = await open({ current: "loud" });
  const row = m.render().find("contrast-warning");
  assert.match(row.text(), /^Loud: 1 pair is hard to read/);
  assert.match(row.text(), /quiet on surface is 1\.5 to 1; 3 to 1 is readable\./);
  assert.equal(row.kids[0].style("text_color"), dark.warning);
  m.unmount();
});

test("Duplicate Theme makes a copy and uses it; Show in Finder shows the folder", async () => {
  let m = await open();
  await m.fire("duplicate-theme", "click");
  assert.equal(m.called("duplicateTheme").length, 1);
  assert.match(m.render().find("theme-note").text(), /Made themes\/managr-copy\.json, and it's in use\./);
  await m.fire("reveal-themes", "click");
  assert.equal(m.called("revealThemes").length, 1);
  m.unmount();
  m = await open({ duplicate: { error: "~/.config/managr/themes is a link" } });
  await m.fire("duplicate-theme", "click");
  assert.equal(m.render().find("theme-note").style("text_color"), dark.danger);
  m.unmount();
});

test("a theme that can't be used is shown, with why", async () => {
  const why = 'Theme "ocean" can\'t be used, so Managr uses its own: semantic.fg: "blue" isn\'t a colour. See themes/ocean.error';
  let m = await open({ problem: why });
  assert.equal(m.render().find("theme-problem").text(), why);
  m.unmount();
  m = await open();
  assert.equal(m.render().find("theme-problem"), null);
  m.unmount();
});

test("contrast: WCAG's ratio, laid over for see-through colours", () => {
  assert.equal(Math.round(contrast("#000000", "#ffffff") * 100) / 100, 21);
  assert.equal(contrast("#777", "#777"), 1);
  assert.ok(Math.abs(contrast("#767676", "#ffffff") - 4.54) < 0.01);
  // Black at half over white is mid grey.
  assert.ok(Math.abs(contrast("#00000080", "#ffffff") - contrast("#7f7f7f", "#ffffff")) < 0.05);
  assert.equal(contrast("blue", "#fff"), null);
  assert.deepEqual(parseColour("#abc"), { r: 0xaa, g: 0xbb, b: 0xcc, a: 1 });
  assert.equal(ratioWords(1.4988, 3), "1.5 to 1");
  assert.equal(ratioWords(2.97, 3), "2.9 to 1");
  assert.equal(ratioWords(4.5), "4.5 to 1");
  assert.equal(ratioWords(3), "3 to 1");
});

test("contrast: the pairs and thresholds; Managr's theme passes in both appearances", () => {
  // Text 4.5 to 1; a badge's fill 3 to 1.
  assert.equal(TEXT, 4.5);
  assert.equal(SHAPE, 3);
  const names = PAIRS.map((p) => `${p.fg}/${p.bg}:${p.min}`);
  for (const want of ["fg/surface:4.5", "muted/raised:4.5", "dim/surface:4.5", "onAccent/accent:4.5", "onAlert/alert:4.5", "onAlert/quiet:4.5", "quiet/surface:3", "quiet/rail:3"]) assert.ok(names.includes(want), want);
  assert.deepEqual(hardPairs(MANAGR), []);
  const loud = hardPairs(LOUD);
  assert.deepEqual(loud.map((p) => [p.fg, p.bg, p.appearance]), [["quiet", "surface", "both"]]);
});

test("contrast: worst first, the appearance named when only one has it, plurals", () => {
  const theme = { light: { ...MANAGR.light, muted: "#cccccc", onAccent: "#3366cc" }, dark: MANAGR.dark };
  const pairs = hardPairs(theme);
  assert.deepEqual(pairs.map((p) => [p.fg, p.bg, p.appearance]), [["onAccent", "accent", "light"], ["muted", "surface", "light"], ["muted", "raised", "light"]]);
  const w = contrastWarning("Ocean", pairs);
  assert.equal(w.title, "Ocean: 3 pairs are hard to read");
  assert.match(w.detail, /^onAccent on accent is 1\.\d to 1 in light; 4\.5 to 1 is readable\.$/);
  assert.equal(contrastWarning("Ocean", []), null);
});
