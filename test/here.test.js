// The rail's "here" apps: from a spaces provider (a mod you add; its
// `spaces.current`) when one shares, else every app with a window (Managr's
// own window reader); and window cards and focusing without spaces.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
import { hereFrom, SPACE_KEY, STALE_MS, clickPlan } from "../mods/apps/apps.js";
import { current } from "./provider-fixture.js";
import { appWindows, focusPlan } from "../mods/popover/pop.js";
import { menuItems } from "../mods/app-menu/menu.js";

const RUN = [
  { name: "Safari", bundle: "com.apple.Safari", helper: false, active: false, hidden: false },
  { name: "Code", bundle: "com.microsoft.VSCode", helper: false, active: true, hidden: false },
  { name: "Music", bundle: "com.apple.Music", helper: false, active: false, hidden: false },
  { name: "Notes", bundle: "com.apple.Notes", helper: false, active: false, hidden: false },
];
const win = (id, bundle, extra = {}) => ({ id, pid: id * 10, bundle, app: bundle.split(".").pop(), title: `w${id}`, frame: { x: 0, y: 0, width: 800, height: 600 }, minimized: false, focused: false, ...extra });
// Managr's reader: Code has two windows, Safari one; Music and Notes none.
const WINDOWS = [win(1, "com.microsoft.VSCode", { focused: true }), win(2, "com.apple.Safari"), win(3, "com.microsoft.VSCode", { minimized: true })];
// A provider's spaces (Rift-shaped): Code here, Safari on the other space.
const SPACES = [
  { index: 0, name: "Main", is_active: true, windows: [{ bundle_id: "com.microsoft.VSCode", window_server_id: 1, id: { pid: 10, idx: 1 }, title: "w1" }] },
  { index: 1, name: "Web", is_active: false, windows: [{ bundle_id: "com.apple.Safari", window_server_id: 2, id: { pid: 20, idx: 1 }, title: "w2" }] },
];

test("the key a spaces provider shares is the one the rail reads", () => {
  assert.equal(SPACE_KEY, "spaces.current");
});

test("without a provider, here is every app with a window, once each", () => {
  const h = hereFrom(null, WINDOWS);
  assert.equal(h.spaces, false);
  assert.deepEqual(h.apps, ["com.microsoft.VSCode", "com.apple.Safari"]);
  assert.equal(h.windows.length, 3);
  assert.deepEqual(hereFrom(undefined, []).apps, []);
});

test("with a provider, here is its space, joined with the reader's windows", () => {
  const shared = current(SPACES, 5000);
  const { spaces, ...rest } = shared;
  assert.deepEqual(rest, { index: 0, name: "Main", apps: ["com.microsoft.VSCode"], windows: [1], elsewhere: ["com.apple.Safari"], at: 5000 });
  // Every space, its windows as windows() has them.
  assert.deepEqual(spaces.map((s) => [s.index, s.name, s.active, s.windows.map((w) => [w.id, w.pid, w.bundle, w.title])]), [[0, "Main", true, [[1, 10, "com.microsoft.VSCode", "w1"]]], [1, "Web", false, [[2, 20, "com.apple.Safari", "w2"]]]]);
  const h = hereFrom(shared, WINDOWS, 5500);
  assert.equal(h.spaces, true);
  assert.equal(h.index, 0);
  assert.deepEqual(h.apps, ["com.microsoft.VSCode"]);
  assert.deepEqual(h.windows.map((w) => w.id), [1]);
  assert.deepEqual(h.elsewhere, ["com.apple.Safari"]);
  assert.equal(h.list.length, 2);
  assert.deepEqual(hereFrom(null, WINDOWS).list, []);
});

test("a provider that stopped sharing is ignored", () => {
  const shared = current(SPACES, 1000);
  assert.equal(hereFrom(shared, WINDOWS, 1000 + STALE_MS).spaces, true);
  assert.equal(hereFrom(shared, WINDOWS, 1001 + STALE_MS).spaces, false);
  // No `at`: taken as live.
  assert.equal(hereFrom({ index: 2, apps: [] }, WINDOWS, 1e12).spaces, true);
  // Not a space.
  assert.equal(hereFrom({ apps: ["x"] }, WINDOWS).spaces, false);
});

test("clicking without spaces raises the app's window from the reader", () => {
  assert.deepEqual(clickPlan("com.microsoft.VSCode", [], false, WINDOWS), { raise: WINDOWS[0] });
  // Not focused: one not minimized first.
  const two = [win(3, "a", { minimized: true }), win(4, "a")];
  assert.equal(clickPlan("a", [], false, two).raise.id, 4);
  assert.equal(clickPlan("a", [], false, [two[0]]).raise.id, 3);
  assert.deepEqual(clickPlan("com.apple.Music", [], false, WINDOWS), { open: "com.apple.Music" });
  // With a provider, through it: Code's window here.
  assert.deepEqual(clickPlan("com.microsoft.VSCode", current(SPACES).spaces, false, WINDOWS), { focus: 1 });
});

test("window cards without spaces list the reader's windows, focused by id", () => {
  const list = appWindows("com.microsoft.VSCode", [], WINDOWS);
  assert.deepEqual(list.map((w) => [w.window_server_id, w.title, w.is_focused, w.space]), [[1, "w1", true, null], [3, "w3", false, null]]);
  assert.equal(list[0].frame.size.width, 800);
  assert.deepEqual(focusPlan(list[0]), { raise: 1 });
  // A window on a space goes through the spaces provider.
  const spaced = appWindows("com.apple.Safari", current(SPACES).spaces, WINDOWS);
  assert.equal(spaced[0].space, 1);
  assert.deepEqual(focusPlan(spaced[0]), { spaces: 2 });
  assert.deepEqual(focusPlan({ id: 7 }), { raise: 7 });
  assert.equal(focusPlan({}), null);
});

test("the app menu lists the reader's windows without spaces", () => {
  const items = menuItems({ bundle: "com.microsoft.VSCode", name: "Code", running: true }, { windows: WINDOWS });
  const windows = items.filter((i) => i.window);
  assert.deepEqual(windows.map((i) => [i.id, i.title, i.detail, i.space]), [["window:1", "w1", null, null], ["window:3", "w3", "Minimized", null]]);
  // No moves to other spaces without spaces.
  assert.ok(!items.some((i) => i.id.startsWith("move:")));
});

// The apps container holding "space", in the harness.
const here = (opts = {}) =>
  mount("apps", {
    props: { holds: "space", icon: 40, side: "left" },
    settings: { windows: { pinned: [] } },
    ...opts,
    fakes: { apps: () => RUN, windows: () => WINDOWS, appIcon: () => null, appOrder: () => [], route: () => null, tileOf: () => null, ...opts.fakes },
  });

const shownApps = (m) => m.render().ids().filter((id) => id.startsWith("app-")).map((id) => id.slice(4));

test("view: without a provider, here shows every app with a window", async () => {
  const m = await here();
  // Music and Notes have no window.
  assert.deepEqual(shownApps(m), ["com.microsoft.VSCode", "com.apple.Safari"]);
  m.unmount();
});

test("view: with a spaces provider, here is that space", async () => {
  const m = await here({ shared: { [SPACE_KEY]: current(SPACES, 1_000_000) } });
  // Code's window here; Safari's is on the other space; Music and Notes,
  // with no windows anywhere, show on every space.
  assert.deepEqual(shownApps(m), ["com.microsoft.VSCode", "com.apple.Music", "com.apple.Notes"]);
  // The provider switches space: here follows within a tenth of a second.
  const switched = SPACES.map((s) => ({ ...s, is_active: !s.is_active }));
  m.state.shared[SPACE_KEY] = current(switched, 1_000_050);
  await m.advance(100);
  assert.ok(m.cx.notified > 0);
  // Safari's window is there; the windowless apps still show.
  assert.deepEqual(shownApps(m), ["com.apple.Safari", "com.apple.Music", "com.apple.Notes"]);
  m.unmount();
});

test("view: here falls back to the reader once the provider goes quiet", async () => {
  const m = await here({ shared: { [SPACE_KEY]: current(SPACES, 1_000_000) } });
  await m.advance(STALE_MS + 100);
  assert.deepEqual(shownApps(m), ["com.microsoft.VSCode", "com.apple.Safari"]);
  m.unmount();
});

test("view: clicking an app without spaces raises its window", async () => {
  const m = await here();
  await m.fire("app-com.microsoft.VSCode", "click");
  assert.deepEqual(m.called("raiseWindow"), [[1]]);
  assert.equal(m.called("request").length, 0);
  m.unmount();
});

test("view: a window card without spaces lists the reader's windows and raises one", async () => {
  const m = await mount("popover", {
    props: { bundle: "com.microsoft.VSCode", name: "Code", at: { x: 60, y: 100, width: 300, height: 60 }, anchor: { x: 6, y: 100, width: 40, height: 40 }, fit: "center", width: 300, height: 120 },
    settings: { window: { preview: false }, windows: {} },
    fakes: { windows: () => WINDOWS, route: () => null, tabs: async () => null, surface: () => null, pointer: () => ({ x: 20, y: 110, buttons: 0 }), frontWindow: () => 1 },
  });
  const ids = m.render().ids();
  assert.ok(ids.includes("w-1") && ids.includes("w-3"));
  await m.fire("w-3", "click");
  assert.deepEqual(m.called("raiseWindow"), [[3]]);
  m.unmount();
});
