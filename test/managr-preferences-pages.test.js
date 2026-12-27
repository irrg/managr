// Preferences as designed (docs/design/2026-12-23/components.md §4, §7):
// the sidebar with its close button, each page's title and line, the Rail
// page's writes, the Mods page's groups, and one mod's page: its settings
// drawn from its schema, a setting that needs another, and its access.
import { test } from "node:test";
import { readdirSync, readFileSync, existsSync } from "node:fs";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";
import { PAGES, startPage, railMods, modGroups, hostHoldings, hostPhrase, declaredMods, settingControls, splitTitle, parseNumber, isOn, tileColor, permissionWhy, permissionState } from "../mods/managr-preferences/prefs.js";

const t = defaultTheme();
const mod = (name, over = {}) => ({ name, title: name[0].toUpperCase() + name.slice(1), description: `${name} line`, problem: null, icon: "blocks", fixed: false, enabled: true, builtIn: true, yours: false, launch: false, app: `dev.irrg.managr.tile.${name}`, notes: [], ...over });
const MODS = [mod("rail", { fixed: true, host: true }), mod("calendar"), mod("trash", { enabled: false }), mod("music"), mod("weather", { yours: true, builtIn: false, problem: "Stopped: error on line 12" }), mod("managr-preferences", { fixed: true })];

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

// The Mods page's section headings, in order.
const HEADINGS = ["Needs a look", "In the rail", "In the popover", "Opens as an app", "Not shown anywhere", "Part of Managr", "Your own", "Other mods"];
const headings = (tree) => {
  const text = tree.text();
  return HEADINGS.map((h) => [h, text.indexOf(h)]).filter(([, at]) => at >= 0).sort((a, b) => a[1] - b[1]).map(([h]) => h);
};

test("Mods: needs a look first (Show Log), then the rail's mods, the others, Managr's own; never Preferences", async () => {
  const m = await open({ page: "mods" });
  const tree = m.render();
  const ids = tree.ids().filter((i) => /^mod-/.test(i));
  assert.deepEqual(ids, ["mod-weather", "mod-trash", "mod-music", "mod-calendar", "mod-rail"]);
  // The rail is a host: its section is headed by its title.
  assert.deepEqual(headings(tree), ["Needs a look", "In the rail", "Not shown anywhere", "Part of Managr", "Your own"]);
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

test("Mods: a section per host, by its title, from what it has embedded and its settings; then apps, then nowhere", async () => {
  const mods = [
    ...MODS,
    mod("popover", { fixed: true, host: true }),
    mod("notes"),
    mod("clock"),
    mod("wifi", { title: "Wi-Fi", launch: true }),
    mod("timer", { launch: true }),
  ];
  const m = await open({
    page: "mods",
    mods,
    // Managr says the rail has the clock embedded now, and the timer (an
    // app too, but in the rail first); the popover's routes place notes.
    settings: { popover: { routes: [{ match: ["*"], mod: "notes" }, { match: ["x"], mod: "none" }] } },
    over: { hostedMods: () => ({ rail: ["clock", "timer"], popover: ["herdr:asks"] }) },
  });
  const tree = m.render();
  assert.deepEqual(headings(tree), ["Needs a look", "In the rail", "In the popover", "Opens as an app", "Not shown anywhere", "Part of Managr", "Your own"]);
  const ids = tree.ids().filter((i) => /^mod-/.test(i));
  assert.deepEqual(ids, ["mod-weather", "mod-trash", "mod-music", "mod-clock", "mod-timer", "mod-notes", "mod-wifi", "mod-calendar", "mod-rail", "mod-popover"]);
  m.unmount();
});

test("Mods: without Managr running, the hosts' settings alone place their mods", async () => {
  const m = await open({ page: "mods", over: { hostedMods: () => null } });
  assert.deepEqual(m.render().ids().filter((i) => /^mod-/.test(i)), ["mod-weather", "mod-trash", "mod-music", "mod-calendar", "mod-rail"]);
  m.unmount();
});

test("a host's page says which mods it holds; a mod in another host says Show in it", async () => {
  let m = await open({ page: "mod:rail", over: { hostedMods: () => ({ rail: ["calendar"] }) } });
  assert.equal(m.render().find("mod-holds").text(), "Holds other mods: Calendar, Trash, Music");
  m.unmount();
  m = await open({ page: "mod:trash" });
  assert.equal(m.render().find("mod-holds"), null);
  m.unmount();
  const mods = [...MODS, mod("popover", { fixed: true, host: true }), mod("notes")];
  m = await open({ page: "mod:notes", mods, settings: { popover: { routes: [{ match: ["*"], mod: "notes" }] } } });
  assert.match(m.render().text(), /Show in the popover/);
  m.unmount();
});

test("a host holds what it and the mods in it open as surfaces (mod.json opens)", () => {
  const mods = [mod("rail", { fixed: true, host: true, opens: ["menu"] }), mod("apps", { opens: ["ghost"] }), mod("menu"), mod("ghost"), mod("lonely")];
  const hosts = hostHoldings(mods, null, () => ({ items: [] }));
  assert.deepEqual(hosts[0].holds, ["apps", "menu", "ghost"]);
  assert.deepEqual(modGroups(mods, hosts).nowhere.map((m) => m.name), ["lonely"]);
});

test("every built-in lists the surfaces it opens in its mod.json's opens", () => {
  const dir = new URL("../mods/", import.meta.url);
  for (const name of readdirSync(dir)) {
    const manifest = new URL(`${name}/mod.json`, dir);
    if (!existsSync(manifest)) continue;
    const opens = JSON.parse(readFileSync(manifest, "utf8")).opens ?? [];
    const opened = new Set();
    for (const f of readdirSync(new URL(`${name}/`, dir)).filter((f) => f.endsWith(".js"))) {
      for (const m of readFileSync(new URL(`${name}/${f}`, dir), "utf8").matchAll(/openSurface\("([^"]+)"/g)) opened.add(m[1]);
    }
    for (const o of opened) assert.ok(opens.includes(o), `${name} opens ${o}: add it to its mod.json's opens`);
  }
});

test("a built-in's high-risk capability looks like any other; a mod you added has a quiet High risk badge by its title", async () => {
  const caps = [{ name: "managrSettings", why: "Saves the apps you keep." }, { name: "agents", why: "Shows a badge on Herdr." }, { name: "windows" }];
  const over = { modDetail: () => ({ schema: {}, values: {}, capabilities: caps }) };
  // Built in: no badge, no red; the why muted as the rest.
  let m = await open({ page: "mod:music", over });
  let tree = m.render();
  assert.equal(tree.find("access-managrSettings-risk"), null);
  assert.doesNotMatch(tree.text(), /High risk/);
  assert.equal(tree.find(/^Saves the apps you keep\.$/).style("text_color"), t.muted);
  assert.equal(tree.find(/^No reason given, so Managr refuses it\.$/).style("text_color"), t.muted);
  assert.match(tree.find("access-agents").text(), /^Herdr's agents/);
  m.unmount();
  // Yours (a copy of a built-in counts): the badge, in warning, by the title; the why still muted.
  for (const who of [{ yours: true, builtIn: false }, { yours: true, builtIn: true }]) {
    m = await open({ page: "mod:music", mods: [mod("music", who)], over });
    tree = m.render();
    const badge = tree.find("access-managrSettings-risk");
    assert.ok(badge, "badged");
    assert.equal(badge.text(), "High risk");
    assert.equal(badge.style("border_color"), t.warning);
    assert.equal(badge.style("text_color"), t.warning);
    assert.equal(badge.style("bg"), undefined);
    assert.match(tree.find("access-managrSettings").text(), /^Managr's settingsHigh risk/);
    assert.equal(tree.find(/^Saves the apps you keep\.$/).style("text_color"), t.muted);
    assert.equal(tree.find("access-agents-risk"), null);
    // A missing why on a mod of yours is a real problem: Managr refuses it.
    assert.equal(tree.find(/^No reason given, so Managr refuses it\.$/).style("text_color"), t.danger);
    m.unmount();
  }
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
  const hosts = hostHoldings(MODS, null, (name) => (name === "rail" ? { items: ["trash"] } : {}));
  assert.deepEqual(hosts, [{ name: "rail", title: "Rail", place: "the rail", heading: "In the rail", holds: ["trash"] }]);
  const g = modGroups(MODS, hosts);
  assert.deepEqual(g.hosts.map((h) => [h.heading, h.mods.map((x) => x.name)]), [["In the rail", ["trash"]]]);
  assert.deepEqual([g.look, g.app, g.nowhere, g.managr].map((l) => l.map((x) => x.name)), [["weather"], [], ["calendar", "music"], ["rail"]]);
  // A mod that embeds others is a host though its mod.json doesn't say so;
  // an empty host has no group; a launchable mod no host holds opens as an app.
  const more = [...MODS, mod("shelf"), mod("timer", { launch: true }), mod("titlebar", { inTiles: true })];
  const h2 = hostHoldings(more, { shelf: ["music", "shelf"], gone: ["x"] }, () => ({}));
  assert.deepEqual(h2.map((h) => [h.name, h.holds]), [["shelf", ["music"]], ["rail", []]]);
  const g2 = modGroups(more, h2);
  assert.deepEqual(g2.hosts.map((h) => h.heading), ["In the shelf"]);
  assert.deepEqual(g2.app.map((x) => x.name), ["timer", "titlebar"]);
  assert.deepEqual(g2.nowhere.map((x) => x.name), ["calendar", "trash", "shelf"]);
  assert.equal(hostPhrase("Rail"), "the rail");
  assert.equal(hostPhrase("Mission Control"), "the Mission Control");
  assert.deepEqual([...declaredMods("popover", { routes: [{ mod: "music" }, { mod: "none" }] })], ["music"]);
  assert.deepEqual([...declaredMods("rail", { items: ["trash"] })], ["apps", "trash"]);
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
