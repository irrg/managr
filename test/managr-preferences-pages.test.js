// Preferences as designed (docs/design/2026-12-23/components.md §4, §7):
// the sidebar with its close button, each page's title and line, the Rail
// page's writes, the Mods page's groups, and one mod's page: its settings
// drawn from its schema, a setting that needs another, and its access.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";
import { PAGES, startPage, railMods, modGroups, settingControls, splitTitle, parseNumber, isOn, tileColor, permissionWhy, permissionState } from "../mods/managr-preferences/prefs.js";

const t = defaultTheme();
const mod = (name, over = {}) => ({ name, title: name[0].toUpperCase() + name.slice(1), description: `${name} line`, problem: null, icon: "blocks", fixed: false, enabled: true, builtIn: true, yours: false, launch: false, app: `dev.irrg.managr.tile.${name}`, notes: [], ...over });
const MODS = [mod("rail", { fixed: true }), mod("calendar"), mod("trash", { enabled: false }), mod("music"), mod("weather", { yours: true, builtIn: false, problem: "Stopped: error on line 12" }), mod("managr-preferences", { fixed: true })];

const SCHEMA = {
  refresh: { type: "number", default: 2, unit: "s", min: 1, title: "How often to read, in seconds" },
  chart: { type: "boolean", default: true, title: "Show the traffic chart" },
  style: { type: "choice", options: ["bars", "line"], default: "bars", needs: "chart", title: "How the chart is drawn" },
  label: { type: "string", default: "", title: "A label above it" },
  hosts: { type: "list", default: [], title: "Hosts to ping" },
  spaces_only: { type: "boolean", default: false, needs: "spaces", title: "Only with spaces" },
};

function open({ page, settings = {}, values = {}, mods = MODS, over = {} } = {}) {
  const state = { values: { refresh: 2, chart: true, style: "bars", label: "", hosts: [], ...values }, mods };
  return mount("managr-preferences", {
    props: page ? { page } : {},
    settings: { rail: { side: "left", items: ["trash"], routes: [{ match: ["com.apple.Music"], mod: "music" }], ...settings.rail }, ...settings },
    fakes: {
      modList: () => state.mods,
      modSettings: () => "{}",
      settingsChanged: () => 0,
      permissions: async () => ({ managr: [], helpers: [], unused: [] }),
      modDetail: () => ({ schema: SCHEMA, values: state.values, capabilities: [{ name: "location", why: "Shows your network's name." }, { name: "clipboard", why: "Copies an address." }] }),
      setModSetting: (name, key, value) => {
        if (key === "refresh" && value > 100) return "too big";
        state.values = { ...state.values, [key]: value };
        return null;
      },
      setModEnabled: (name, on) => {
        state.mods = state.mods.map((m) => (m.name === name ? { ...m, enabled: on } : m));
      },
      ...over,
    },
  }).then((m) => Object.assign(m, { values: () => state.values }));
}

test("the sidebar: a panel with the close button on top, then the five pages; the current one marked", async () => {
  const m = await open();
  const tree = m.render();
  const side = tree.find("sidebar");
  assert.equal(side.style("w"), t.component.tile.sidebarWidth);
  assert.equal(side.style("rounded"), t.component.tile.sidebarRadius);
  assert.equal(side.style("bg"), t.rail);
  assert.equal(side.style("border_color"), t.border);
  assert.ok(side.find("close"), "the close button is in the sidebar");
  assert.deepEqual(side.ids().filter((i) => i.startsWith("page-")), PAGES.map((p) => `page-${p.id}`));
  assert.equal(tree.find("page-rail").style("bg"), t.selected);
  await m.fire("close", "click");
  assert.equal(m.called("closeWindow").length, 1);
  // Its top strip drags the window, and so does the page's head.
  m.render().find("sidebar-top").handlers["mouse_down:left"]();
  m.render().find("page-head").handlers["mouse_down:left"]();
  assert.equal(m.called("moveWindow").length, 2);
  m.unmount();
});

test("every page has a title and one line under it", async () => {
  for (const p of PAGES) {
    const m = await open({ page: p.id });
    const head = m.render().find("page-head");
    assert.equal(head.kids[0].text(), p.title);
    assert.equal(head.kids[1].text(), p.line);
    assert.ok(p.line.endsWith("."), p.id);
    m.unmount();
  }
  assert.deepEqual(startPage("mod:wifi"), { page: "mod", mod: "wifi" });
  assert.deepEqual(startPage("nope"), { page: "rail", mod: null });
});

test("Rail: the edges are choice tiles that write the rail's side; the Dock's switch; Open Setup", async () => {
  const m = await open();
  assert.equal(m.view.page, "rail");
  await m.fire("edge-right", "click");
  assert.equal(m.state.settings.rail.side, "right");
  assert.deepEqual(m.called("setSetting"), [["side", "right", "rail"]]);
  // The chosen edge isn't written again.
  await m.fire("edge-right", "click");
  assert.equal(m.called("setSetting").length, 1);
  // Hide the Dock: the rail's opt-in, off until you turn it on.
  // A guarded switch: drawn as disabled until it's been shown a moment.
  assert.equal(m.render().find("hide-dock").kids[0].style("bg"), t.control);
  await m.advance(500);
  assert.equal(m.render().find("hide-dock").kids[0].style("bg"), t.input);
  await m.fireArmed("hide-dock", "click");
  assert.deepEqual(m.called("setSetting").at(-1), ["hide_dock", true, "rail"]);
  assert.equal(m.render().find("hide-dock").kids[0].style("bg"), t.accent);
  await m.fire("open-setup", "click");
  assert.deepEqual(m.called("openSetup"), [[]]);
  // The rail's own settings are a mod's page away.
  await m.fire("rail-settings", "click");
  assert.equal(m.view.page, "mod");
  assert.equal(m.view.mod, "rail");
  m.unmount();
});

test("Mods: needs a look first (Show Log), then the rail's mods, the others, Managr's own; never Preferences", async () => {
  const m = await open({ page: "mods" });
  const tree = m.render();
  const ids = tree.ids().filter((i) => /^mod-/.test(i));
  assert.deepEqual(ids, ["mod-weather", "mod-trash", "mod-music", "mod-calendar", "mod-rail"]);
  assert.match(tree.find("mod-weather").text(), /Stopped: error on line 12/);
  await m.fire("log-weather", "click");
  assert.deepEqual(m.called("showModLog"), [["weather"]]);
  // A row's switch is on or off (off is grey); Managr's own have none.
  // (A guarded switch, drawn as disabled until it's been shown a moment.)
  await m.advance(500);
  assert.equal(m.render().find("switch-trash").kids[0].style("bg"), t.input);
  assert.equal(tree.find("switch-rail"), null);
  await m.fireArmed("switch-trash", "click");
  assert.deepEqual(m.called("setModEnabled"), [["trash", true]]);
  // The row opens the mod's page.
  await m.fire("mod-calendar", "click");
  assert.equal(m.view.page, "mod");
  assert.equal(m.render().find("page-head").kids[0].text(), "Calendar");
  m.unmount();
});

test("a mod's page: Show in the rail, then its settings as controls from its schema", async () => {
  const m = await open({ page: "mod:trash" });
  let tree = m.render();
  // In the rail (an item): "Show in the rail", its switch the mod's.
  assert.match(tree.text(), /Show in the rail/);
  await m.fireArmed("mod-enabled", "click");
  assert.deepEqual(m.called("setModEnabled"), [["trash", true]]);
  // A switch.
  await m.fire("set-chart", "click");
  assert.deepEqual(m.called("setModSetting").at(-1), ["trash", "chart", false]);
  // A choice: rows to pick from, the chosen one checked in t.focus.
  await m.fire("set-chart", "click");
  tree = m.render();
  assert.equal(tree.find("set-style-bars").kids[0].style("text_color"), t.focus);
  assert.equal(tree.find("set-style-bars").handlers.click, undefined);
  await m.fire("set-style-line", "click");
  assert.deepEqual(m.called("setModSetting").at(-1), ["trash", "style", "line"]);
  // A number: written on Return, checked against its schema first.
  const refresh = m.view.inputs.get("refresh");
  refresh.set_value("0");
  refresh.emit("submit", m.cx);
  assert.match(m.render().find("set-refresh").text(), /At least 1 s\./);
  refresh.set_value("30");
  refresh.emit("blur", m.cx);
  assert.deepEqual(m.called("setModSetting").at(-1), ["trash", "refresh", 30]);
  refresh.set_value("500");
  refresh.emit("submit", m.cx);
  assert.match(m.render().find("set-refresh").text(), /too big/);
  // Text, emptied, is unset.
  m.view.inputs.get("label").set_value("Home");
  m.view.inputs.get("label").emit("submit", m.cx);
  assert.deepEqual(m.called("setModSetting").at(-1), ["trash", "label", "Home"]);
  // A list goes to the JSON editor, scoped to the mod's block.
  assert.ok(m.render().find("settings-editor"));
  assert.match(m.render().text(), /Hosts to ping: edited as text/);
  assert.equal(m.view.editing, "trash");
  m.unmount();
});

test("a setting that needs another is disabled until that one is on", async () => {
  const m = await open({ page: "mod:music", values: { chart: false } });
  const tree = m.render();
  assert.match(tree.text(), /Only once Show the traffic chart is on\./);
  const line = tree.find("set-style-line");
  assert.equal(line.handlers.click, undefined);
  assert.equal(line.style("text_color"), t.disabled);
  // A provider's setting (needs "spaces") arrives filtered by Managr
  // (modDetail): it isn't one that waits on another setting.
  assert.equal(tree.find("set-spaces_only").kids[0].style("bg"), t.input);
  m.unmount();
});

test("a mod's page shows what it uses next to why, with Managr's permission for it", async () => {
  const m = await open({ page: "mod:calendar", over: { permissions: async () => ({ managr: [{ key: "location", title: "Location", status: "denied", why: "x", mods: [], settingsUrl: "x-apple.systempreferences:loc" }], helpers: [], unused: [] }) } });
  await m.settle();
  const tree = m.render();
  assert.ok(tree.find(/^Shows your network's name\.$/));
  assert.ok(tree.find("access-location-settings"), "denied: Open Settings…");
  await m.fire("access-location-settings", "click");
  assert.deepEqual(m.called("openSystemSettings"), [["x-apple.systempreferences:loc"]]);
  // A capability macOS doesn't ask about: its reason, nothing to allow.
  assert.match(tree.find("access-clipboard").text(), /Clipboard.*Copies an address\./);
  // Not in the rail: On, not Show in the rail.
  assert.match(tree.text(), /^(?!.*Show in the rail)/s);
  m.unmount();
});

test("Edit a Copy and Use Built-in stay on a mod's page", async () => {
  let m = await open({ page: "mod:music" });
  await m.fire("copy-mod", "click");
  assert.deepEqual(m.called("copyMod"), [["music"]]);
  m.unmount();
  m = await open({ page: "mod:music", mods: [mod("music", { yours: true })] });
  await m.fire("drop-mod", "click");
  assert.deepEqual(m.called("dropModCopy"), [["music"]]);
  assert.ok(m.render().find("show-mod"));
  m.unmount();
});

test("the pure parts: rail mods, groups, controls, titles, numbers", () => {
  assert.deepEqual([...railMods({ sections: [{ apps: [] }, { items: ["trash", "wifi"] }, { mod: "calendar" }], routes: [{ mod: "none" }, { mod: "music" }] })], ["apps", "trash", "wifi", "calendar", "music"]);
  assert.deepEqual([...railMods({ items: ["trash"] })], ["apps", "trash"]);
  const g = modGroups(MODS, new Set(["trash"]));
  assert.deepEqual(Object.fromEntries(Object.entries(g).map(([k, v]) => [k, v.map((x) => x.name)])), { look: ["weather"], rail: ["trash"], other: ["calendar", "music"], managr: ["rail"] });
  const c = settingControls(SCHEMA, { chart: false });
  assert.deepEqual(c.map((x) => [x.key, x.kind, x.disabled]), [["refresh", "number", false], ["chart", "toggle", false], ["style", "choice", true], ["label", "text", false], ["hosts", "editor", false], ["spaces_only", "toggle", false]]);
  // Needs a setting that's unset falls back to its default.
  assert.equal(settingControls(SCHEMA, {}).find((x) => x.key === "style").disabled, false);
  // A number needed: on once set.
  assert.equal(settingControls({ length: { type: "number", default: null, title: "L" }, position: { type: "choice", options: ["a"], default: "a", needs: "length", title: "P" } }, { length: null })[1].disabled, true);
  assert.deepEqual(splitTitle("Icon size, in 4 pt steps; drag it"), { label: "Icon size", note: "In 4 pt steps; drag it" });
  assert.deepEqual(splitTitle("Show seconds"), { label: "Show seconds", note: null });
  assert.equal(parseNumber("", {}), null);
  assert.equal(parseNumber("4", { min: 1 }), 4);
  assert.deepEqual(parseNumber("x", {}), { error: "Type a number." });
  assert.deepEqual(parseNumber("9", { max: 5, unit: "pt" }), { error: "At most 5 pt." });
  assert.equal(isOn(0), true);
  assert.equal(isOn([]), false);
  assert.equal(tileColor("calendar"), "orange");
  assert.equal(tileColor("zzz"), tileColor("zzz"));
  assert.equal(permissionWhy({ why: "Shows your next event.", mods: [{ title: "Calendar" }, { title: "Today" }] }), "Shows your next event. Used by Calendar and Today.");
  assert.equal(permissionState({ key: "accessibility", status: "denied" }), "needed");
  assert.equal(permissionState({ key: "calendar", status: "denied" }), "denied");
  assert.equal(permissionState({ key: "calendar", status: "not_asked" }), "later");
});
