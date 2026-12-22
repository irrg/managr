// The spaces provider contract: with no provider on, the rail, a window
// card and the app menu say nothing of spaces; with one, they ask it
// through request("spaces", …), and the provider (the spaces mod) does
// what's asked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
import { current, steps, SPACE_KEY } from "../mods/spaces/current.js";

const win = (id, bundle, extra = {}) => ({ id, pid: id * 10, bundle, app: bundle.split(".").pop(), title: `w${id}`, frame: { x: 0, y: 0, width: 800, height: 600 }, minimized: false, focused: false, ...extra });
// Managr's reader: two Code windows.
const WINDOWS = [win(1, "com.microsoft.VSCode", { focused: true }), win(3, "com.microsoft.VSCode")];
// The engine's spaces (what the spaces mod reads): one Code window here,
// one on "Web".
const ENGINE = [
  { index: 0, name: "Main", is_active: true, windows: [{ bundle_id: "com.microsoft.VSCode", window_server_id: 1, id: { pid: 10, idx: 1 }, title: "w1", is_focused: true }] },
  { index: 1, name: "Web", is_active: false, windows: [{ bundle_id: "com.microsoft.VSCode", window_server_id: 3, id: { pid: 10, idx: 2 }, title: "w3" }] },
];
const providerOn = { provider: (k) => (k === "spaces" ? "spaces" : null) };
const withSpaces = () => ({ [SPACE_KEY]: current(ENGINE, 1_000_000) });

test("steps: what each verb asks of the engine", () => {
  assert.deepEqual(steps("switch", { index: 2 }, ENGINE), [{ switch: 2 }]);
  assert.deepEqual(steps("moveWindow", { window: 3, index: 0 }, ENGINE), [{ move: 3, to: 0 }]);
  // Here: just focus; elsewhere: its space first.
  assert.deepEqual(steps("focus", { window: 1 }, ENGINE), [{ focus: ENGINE[0].windows[0] }]);
  assert.deepEqual(steps("focus", { window: 3 }, ENGINE), [{ switch: 1 }, { focus: ENGINE[1].windows[0] }]);
  // Bring: moved here and focused, never switching back to where it was.
  assert.deepEqual(steps("bring", { window: 3, index: 0 }, ENGINE), [{ move: 3, to: 0 }, { focus: ENGINE[1].windows[0] }]);
  // Unknown verbs, windows or bad arguments: nothing.
  assert.deepEqual(steps("focus", { window: 99 }, ENGINE), []);
  assert.deepEqual(steps("explode", {}, ENGINE), []);
  assert.deepEqual(steps("switch", { index: "2" }, ENGINE), []);
  assert.deepEqual(steps("moveWindow", null, ENGINE), []);
});

test("view: the spaces mod does what it's asked, through the engine", async () => {
  const queue = [{ verb: "focus", args: { window: 3 }, from: "apps", at: 1_000_000 }];
  const m = await mount("spaces", {
    props: { icon: 40, side: "left" },
    settings: { windows: {} },
    fakes: { spaces: () => ENGINE, managed: () => true, provider: () => "spaces", nextRequest: () => (queue.length ? Promise.resolve(queue.shift()) : new Promise(() => {})) },
  });
  assert.deepEqual(m.called("switchSpace"), [[1]]);
  assert.deepEqual(m.called("focusWindow"), [[ENGINE[1].windows[0]]]);
  m.unmount();
});

test("view: the spaces mod, when it isn't the provider, neither shares nor drives the engine", async () => {
  const queue = [{ verb: "switch", args: { index: 1 }, from: "apps", at: 1_000_000 }];
  const m = await mount("spaces", {
    props: { icon: 40, side: "left" },
    settings: { windows: {} },
    fakes: { spaces: () => ENGINE, managed: () => true, provider: () => "aerospace", nextRequest: () => (queue.length ? Promise.resolve(queue.shift()) : new Promise(() => {})) },
  });
  await m.advance(1100);
  assert.equal(m.called("spaces").length, 0);
  assert.equal(m.called("switchSpace").length, 0);
  assert.equal(m.state.shared[SPACE_KEY], undefined);
  m.unmount();
});

const popover = (opts = {}) =>
  mount("popover", {
    props: { bundle: "com.microsoft.VSCode", name: "Code", at: { x: 60, y: 100, width: 300, height: 60 }, anchor: { x: 6, y: 100, width: 40, height: 40 }, fit: "center", width: 300, height: 120 },
    settings: { window: { preview: false }, windows: { spaces: [{ name: "Main" }, { name: "Web" }] } },
    ...opts,
    fakes: { windows: () => WINDOWS, route: () => null, tabs: async () => null, surface: () => null, pointer: () => ({ x: 20, y: 110, buttons: 0 }), frontWindow: () => 1, ...opts.fakes },
  });

test("view: a window card without a provider says nothing of spaces", async () => {
  const m = await popover();
  const root = m.render();
  assert.ok(root.ids().includes("w-1") && root.ids().includes("w-3"));
  assert.doesNotMatch(root.text(), /space|Main|Web/i);
  await m.fire("w-3", "click");
  assert.deepEqual(m.called("raiseWindow"), [[3]]);
  assert.equal(m.called("request").length, 0);
  m.unmount();
});

test("view: a window card with a provider names the other space and asks it", async () => {
  const m = await popover({ shared: withSpaces(), fakes: providerOn });
  assert.match(m.render().text(), /Web/);
  await m.fire("w-3", "click");
  assert.deepEqual(m.called("request"), [["spaces", "focus", { window: 3 }]]);
  assert.equal(m.called("raiseWindow").length, 0);
  m.unmount();
});

const menu = (opts = {}) =>
  mount("app-menu", {
    props: { bundle: "com.microsoft.VSCode", name: "Code", running: true, width: 220 },
    settings: { windows: { pinned: [], spaces: [{ name: "Main" }, { name: "Web" }], all_spaces: [] } },
    ...opts,
    fakes: { windows: () => WINDOWS, route: () => null, screens: () => [], ...opts.fakes },
  });

test("view: the app menu without a provider: no space items, Pin pins to the rail", async () => {
  const m = await menu();
  const root = m.render();
  assert.doesNotMatch(root.text(), /space|Move to/i);
  await m.fire("pin", "click");
  assert.deepEqual(m.called("setSetting"), [["pinned", ["com.microsoft.VSCode"], "windows"]]);
  assert.equal(m.called("request").length, 0);
  m.unmount();
});

test("view: the app menu with a provider moves through it", async () => {
  const m = await menu({ shared: withSpaces(), fakes: providerOn });
  const root = m.render();
  assert.match(root.text(), /Show on All Spaces/);
  assert.match(root.text(), /Move to Web/);
  await m.fire("move:1", "click");
  assert.deepEqual(m.called("request"), [["spaces", "moveWindow", { window: 1, index: 1 }]]);
  m.unmount();
});

test("view: the app menu's window on another space is focused through the provider", async () => {
  const m = await menu({ shared: withSpaces(), fakes: providerOn });
  await m.fire("window:1:3", "click");
  assert.deepEqual(m.called("request"), [["spaces", "focus", { window: 3 }]]);
  m.unmount();
});

const RUN = [{ name: "Code", bundle: "com.microsoft.VSCode", helper: false, active: true, hidden: false }];
const apps = (opts = {}) =>
  mount("apps", {
    props: { holds: "space", icon: 40, side: "left" },
    settings: { windows: { pinned: [] } },
    ...opts,
    fakes: { apps: () => RUN, windows: () => WINDOWS, appIcon: () => null, lastSpaces: () => ({}), appOrder: () => [], route: () => null, tileOf: () => null, ...opts.fakes },
  });

test("view: clicking an app with a provider asks it to focus the window here", async () => {
  const m = await apps({ shared: withSpaces(), fakes: providerOn });
  await m.fire("app-com.microsoft.VSCode", "click");
  assert.deepEqual(m.called("request"), [["spaces", "focus", { window: 1 }]]);
  assert.equal(m.called("raiseWindow").length, 0);
  m.unmount();
});

test("view: clicking a pinned app whose window is elsewhere brings it in one request", async () => {
  const m = await apps({ props: { holds: "pinned", icon: 40, side: "left" }, shared: withSpaces(), settings: { windows: { pinned: ["com.microsoft.VSCode"] } }, fakes: { ...providerOn } });
  // Only Code's window on "Web": the one here closed.
  const away = current([{ ...ENGINE[0], windows: [] }, ENGINE[1]], 1_000_000);
  m.state.shared[SPACE_KEY] = away;
  m.render();
  await m.fire("app-com.microsoft.VSCode", "click");
  assert.deepEqual(m.called("request"), [["spaces", "bring", { window: 3, index: 0 }]]);
  m.unmount();
});
