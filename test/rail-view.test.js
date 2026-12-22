// Views in the harness: the rail's item cards, a spaces provider's place
// and the popover's closing grace.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";

const screen = { main: true, visible: { x: 0, y: 0, width: 1440, height: 900 } };
const bounds = { x: 6, y: 700, width: 40, height: 40 };
const popoverOpen = (k) => (k === "popover" ? "popover" : null);

const rail = (opts = {}) =>
  mount("rail", {
    settings: { rail: { items: ["trash", "preferences"] }, windows: {} },
    ...opts,
    fakes: { screens: () => [screen], ...opts.fakes },
  });

test("the rail draws a card spot for each item", async () => {
  const m = await rail();
  const ids = m.render().ids();
  assert.ok(ids.includes("card-trash"));
  assert.ok(ids.includes("card-preferences"));
  assert.equal(m.called("setFrame").length, 1);
  m.unmount();
});

test("resting on an item opens its card, lit", async () => {
  const m = await rail();
  await m.fire("card-trash", "mouse_move", { bounds });
  assert.equal(m.called("openSurface").length, 0);
  await m.advance(150);
  const [[name, opts]] = m.called("openSurface");
  assert.equal(name, "popover");
  assert.equal(opts.props.item, "trash");
  assert.equal(m.state.shared.lit, "trash");
  m.unmount();
});

test("leaving the item first cancels its card", async () => {
  const m = await rail();
  await m.fire("card-trash", "mouse_move", { bounds });
  await m.fire("card-trash", "hover", false);
  await m.advance(500);
  assert.equal(m.called("openSurface").length, 0);
  m.unmount();
});

test("with a card open, another item's opens at once", async () => {
  const m = await rail({ fakes: { openSurfaceKey: popoverOpen } });
  await m.fire("card-trash", "mouse_move", { bounds });
  assert.equal(m.called("openSurface").length, 1);
  m.unmount();
});

// A spaces provider of yours, on (none ships with 0.1).
const withSpaces = { provider: (k) => (k === "spaces" ? "my-spaces" : null) };

test("an unknown small_icons (the old storeys) lies in a row, without errors", async () => {
  const m = await rail({ settings: { rail: { icon_size: 64, small_icons: "storeys", items: ["trash", "preferences"] }, windows: {} }, fakes: withSpaces });
  const root = m.render();
  assert.ok(!root.ids().includes("storeys"));
  // A row: each item drawn by itself in the rail, no pairs.
  assert.ok(root.ids().includes("card-trash") && root.ids().includes("card-preferences"));
  assert.ok(root.ids().includes("line-2"));
  m.unmount();
});

test("the lit item follows shared('lit')", async () => {
  const m = await rail();
  const before = m.cx.notified;
  m.state.shared.lit = "trash";
  await m.advance(33);
  assert.ok(m.cx.notified > before);
  m.unmount();
});

test("dragging the inner edge saves the icon size on release", async () => {
  let p = { x: 50, y: 400 };
  const m = await rail({ fakes: { pointer: () => p } });
  await m.fire("resize", "mouse_down:left");
  p = { x: 200, y: 400 };
  const root = m.render();
  await m.fire(root, "window_mouse_move");
  await m.fire(m.render(), "window_mouse_up:left");
  const saved = m.called("setSetting").filter(([k]) => k === "icon_size" || k === "wide");
  assert.ok(saved.length >= 1);
  m.unmount();
});

test("wide, the rail fills the screen's height, its ends don't drag", async () => {
  const m = await rail({ settings: { rail: { wide: true, length: 300, position: "start", items: [] }, windows: {} } });
  const [frame] = m.called("setFrame").at(-1);
  // The visible height (900) less the margins (5 each), in its shadow's room.
  assert.equal(m.view.frame.height, 890);
  assert.equal(m.view.frame.y, 5);
  assert.ok(frame.height > 890);
  const ids = m.render().ids();
  assert.ok(!ids.includes("length-start") && !ids.includes("length-end"));
  // Narrow, the length applies.
  const n = await rail({ settings: { rail: { length: 300, items: [] }, windows: {} } });
  assert.equal(n.view.frame.height, 300);
  m.unmount();
  n.unmount();
});

test("wide, pinned apps show whole until this space's apps would lose their rows", async () => {
  const pinned = ["a", "b", "c", "d", "e"].map((b) => `com.x.${b}`);
  const m = await rail({ settings: { rail: { wide: true, pinned_size: 82, items: [] }, windows: { pinned } } });
  // Five pinned apps are 208; with three rows of this space's (124) in 600, all show.
  await m.fire("scroll-s0-kept", "size_change", { width: 240, height: 208 });
  await m.fire("scroll-s0-running", "size_change", { width: 240, height: 392 });
  assert.equal(m.view.pinnedSize(), null);
  // In 300, they fall back to pinned_size.
  await m.fire("scroll-s0-running", "size_change", { width: 240, height: 92 });
  assert.equal(m.view.pinnedSize(), 82);
  assert.equal(m.view.trim, 0);
  m.unmount();
});

// The popover.
const popover = (pointerAt, opts = {}) =>
  mount("popover", {
    props: { bundle: "com.x", name: "X", at: { x: 60, y: 690, width: 300, height: 60 }, anchor: { x: 6, y: 700, width: 40, height: 40 }, fit: "center", width: 300, height: 60, ...opts.props },
    settings: { window: {}, windows: {} },
    shared: { lit: "com.x" },
    fakes: { screens: () => [screen], pointer: () => pointerAt(), ...opts.fakes },
  });

test("the popover stays while the pointer is on the icon or the card", async () => {
  let p = { x: 20, y: 720 };
  const m = await popover(() => p);
  await m.advance(1000);
  p = { x: 200, y: 720 };
  await m.advance(1000);
  // The gap between them counts too.
  p = { x: 52, y: 720 };
  await m.advance(1000);
  assert.equal(m.called("closeWindow").length, 0);
  m.unmount();
});

test("the popover closes after its grace, and its row stops being lit", async () => {
  let p = { x: 20, y: 720 };
  const m = await popover(() => p);
  p = { x: 800, y: 100 };
  await m.advance(200);
  assert.equal(m.called("closeWindow").length, 0);
  p = { x: 20, y: 720 };
  await m.advance(100);
  p = { x: 800, y: 100 };
  await m.advance(200);
  assert.equal(m.called("closeWindow").length, 0, "coming back restarts the grace");
  await m.advance(50);
  assert.ok(m.called("closeWindow").length >= 1);
  assert.equal(m.state.shared.lit, null);
  m.unmount();
});

test("an item's popover draws its mod", async () => {
  const m = await popover(() => ({ x: 20, y: 720 }), { props: { item: "trash", bundle: undefined } });
  const mods = m.render().findAll((e) => e.kind === "mod");
  assert.deepEqual(mods.map((e) => e.mod), ["trash"]);
  m.unmount();
});

test("an app's signals show first; × dismisses, a click opens", async () => {
  const sig = { source: "s", id: "1", app: "com.x", title: "Hi", urgency: "high" };
  const m = await popover(() => ({ x: 20, y: 720 }), { fakes: { signals: () => [sig] } });
  assert.ok(m.render().find(/^Hi$/));
  await m.fire("x-s-1", "click");
  assert.deepEqual(m.called("dismissSignal"), [["s", "1"]]);
  await m.fire("s-s-1", "click");
  assert.deepEqual(m.called("openSignal"), [["s", "1"]]);
  assert.equal(m.called("closeWindow").length, 1);
  m.unmount();
});


// The rail's embedded mods, by key.
const modKeys = (root) => root.findAll((e) => e.kind === "mod").map((e) => e.key);

test("the spaces show while a provider is on, and go when it's switched off", async () => {
  let on = true;
  const m = await rail({ fakes: { provider: (k) => (k === "spaces" && on ? "my-spaces" : null) } });
  let root = m.render();
  // The default rail places the provider's mod after the apps.
  assert.ok(modKeys(root).includes("s1-my-spaces"));
  assert.ok(root.ids().includes("line-2"));
  // Switched off live (Preferences): drawn again within a second, without.
  on = false;
  const before = m.cx.notified;
  await m.advance(1000);
  assert.ok(m.cx.notified > before);
  root = m.render();
  assert.ok(!modKeys(root).includes("s1-my-spaces"));
  assert.ok(!root.ids().includes("line-2"));
  // The apps here and the items stay.
  assert.ok(modKeys(root).includes("s0-running") && modKeys(root).includes("s0-kept"));
  assert.ok(root.ids().includes("card-trash") && root.ids().includes("line-1"));
  // And back on.
  on = true;
  await m.advance(1000);
  assert.ok(modKeys(m.render()).includes("s1-my-spaces"));
  m.unmount();
});

test("without a provider the rail is a Dock: no spaces", async () => {
  const m = await rail({ settings: { rail: { side: "left", wide: true, items: ["trash"] }, windows: {} } });
  const root = m.render();
  assert.ok(!modKeys(root).some((k) => /spaces/.test(k)));
  assert.doesNotMatch(root.text(), /engine|space/i);
  m.unmount();
});

test("an item whose mod is switched off isn't drawn", async () => {
  const m = await rail({ fakes: { modEnabled: (n) => n !== "trash" } });
  const ids = m.render().ids();
  assert.ok(!ids.includes("card-trash"));
  assert.ok(ids.includes("card-preferences"));
  m.unmount();
});

// Sections (decision 0030).
const modsOf = (root) => root.findAll((e) => e.kind === "mod");

test("Robb's settings, with no sections: the rail is today's", async () => {
  const pinned = ["com.apple.iCal", "com.apple.finder", "com.fastmail.mac.Fastmail", "com.apple.Music", "com.apple.Home"];
  const m = await rail({
    settings: { rail: { side: "right", wide: false, autohide: true, position: "center", icon_size: 32, items: ["trash", "preferences"], small_icons: "storeys", hide_dock: true }, windows: { pinned } },
  });
  const root = m.render();
  const mods = modsOf(root);
  assert.deepEqual(mods.map((e) => e.key), ["s0-kept", "s0-running", "item-trash", "item-preferences"]);
  assert.deepEqual(mods[0].props.apps, pinned);
  assert.deepEqual(mods[1].props.claimed, pinned);
  assert.equal(mods[1].props.holds, "space");
  // The line between the pinned and running apps drags; the one before the items doesn't.
  const ids = root.ids();
  assert.ok(ids.includes("drag-line-0-running") && ids.includes("line-1") && !ids.includes("drag-line-1"));
  assert.ok(ids.includes("scroll-s0-kept") && ids.includes("scroll-s0-running"));
  m.unmount();
});

test("two apps sections and a running one: each its own apps mod, earlier claims passed on", async () => {
  const sections = [{ apps: ["com.adobe.*"], name: "Work" }, { apps: ["com.apple.Music"], running: true }, { items: ["trash"] }];
  const m = await rail({ settings: { rail: { sections }, windows: { pinned: ["ignored.app.x"] } } });
  const mods = modsOf(m.render());
  assert.deepEqual(mods.map((e) => e.key), ["s0-kept", "s1-kept", "s1-running", "item-trash"]);
  assert.deepEqual(mods[1].props.claimed, ["com.adobe.*"]);
  assert.deepEqual(mods[2].props.claimed, ["com.adobe.*", "com.apple.Music"]);
  assert.deepEqual(mods.map((e) => e.props.section), [0, 1, 1, undefined]);
  // Lines: after Work (drags its size), inside the running section, before the items.
  const ids = m.render().ids();
  assert.ok(ids.includes("drag-line-1") && ids.includes("drag-line-1-running") && ids.includes("line-2"));
  m.unmount();
});

test("dragging the line after a section saves its size in sections", async () => {
  let p = { x: 1400, y: 100 };
  const sections = [{ apps: ["a.b.c", "d.e.f", "g.h.i"] }, { apps: [], running: true }];
  const m = await rail({ settings: { rail: { side: "right", sections }, windows: {} }, fakes: { pointer: () => p } });
  await m.fire("drag-line-1", "mouse_down:left");
  p = { x: 1400, y: 50 };
  await m.fire(m.render(), "window_mouse_move");
  const [[key, value]] = m.called("setSetting").filter(([k]) => k === "sections");
  assert.equal(key, "sections");
  assert.equal(value[0].size, 82);
  assert.deepEqual(value[0].apps, sections[0].apps);
  m.unmount();
});

test("a second running section shows only its kept apps", async () => {
  const m = await rail({ settings: { rail: { sections: [{ apps: [], running: true }, { apps: ["a.b.c"], running: true }] }, windows: {} } });
  assert.deepEqual(modsOf(m.render()).map((e) => e.key), ["s0-kept", "s0-running", "s1-kept"]);
  m.unmount();
});

test("a mod section takes its mod's length; size overrides it; a switched-off one goes", async () => {
  const sections = [{ mod: "clock", props: { face: "big" } }, { mod: "music", size: 90 }, { mod: "off" }, { items: ["trash", "preferences"], size: 40 }];
  const m = await rail({
    settings: { rail: { sections }, windows: {} },
    fakes: { modLength: (n) => (n === "clock" ? 60 : null), modEnabled: (n) => n !== "off" },
  });
  const root = m.render();
  const mods = modsOf(root);
  assert.deepEqual(mods.map((e) => e.key), ["s0-clock", "s1-music", "item-trash", "item-preferences"]);
  assert.equal(mods[0].props.length, 60);
  assert.equal(mods[0].props.face, "big");
  assert.equal(mods[0].props.place, "section");
  assert.equal(mods[1].props.length, 90);
  // Each scrolls on its own; sized items too.
  const ids = root.ids();
  assert.ok(ids.includes("scroll-s0-clock") && ids.includes("scroll-s1-music") && ids.includes("scroll-s2-items"));
  assert.ok(ids.includes("card-trash") && ids.includes("card-preferences"));
  m.unmount();
});

test("items sections: their mods as today's items, each once", async () => {
  const m = await rail({ settings: { rail: { sections: [{ items: ["trash"] }, { items: ["preferences", "trash"] }] }, windows: {} } });
  const root = m.render();
  assert.deepEqual(modsOf(root).map((e) => e.key), ["item-trash", "item-preferences"]);
  assert.ok(root.ids().includes("line-1"));
  m.unmount();
});

// The apps mod in a section.
const APPS = [{ name: "Code", bundle: "com.microsoft.VSCode", helper: false, active: true, hidden: false }];
const appsIn = (props, sections) =>
  mount("apps", {
    props: { icon: 40, side: "left", frame: { x: 0, y: 0, width: 100, height: 900 }, ...props },
    settings: { rail: { sections }, windows: { pinned: ["old.pinned.app"] } },
    fakes: { apps: () => APPS, windows: () => [{ id: 1, pid: 1, bundle: "com.microsoft.VSCode", title: "x" }], appIcon: () => null, appOrder: () => [], route: () => null, tileOf: () => null },
  });

test("view: an app in the running apps offers Keep in Rail, into its section's list", async () => {
  const sections = [{ apps: ["com.apple.Music"] }, { mod: "apps", props: { apps: [], running: true } }];
  const m = await appsIn({ holds: "space", section: 1, claimed: ["com.apple.Music"] }, sections);
  await m.fire("app-com.microsoft.VSCode", "mouse_down:right", { bounds: { x: 0, y: 0, width: 40, height: 40 } });
  const [[name, opts]] = m.called("openSurface");
  assert.equal(name, "app-menu");
  assert.equal(opts.props.keep.id, "keep");
  assert.deepEqual(opts.props.keep.edit, { block: "rail", key: "sections", value: [sections[0], { mod: "apps", props: { apps: ["com.microsoft.VSCode"], running: true } }] });
  m.unmount();
});

test("view: a kept app offers Remove from Rail; an app a pattern keeps, neither", async () => {
  const m = await appsIn({ holds: "kept", section: 0, apps: ["com.microsoft.VSCode"] }, [{ apps: ["com.microsoft.VSCode"] }]);
  await m.fire("app-com.microsoft.VSCode", "mouse_down:right", { bounds: { x: 0, y: 0, width: 40, height: 40 } });
  assert.equal(m.called("openSurface")[0][1].props.keep.id, "remove");
  m.unmount();
  const g = await appsIn({ holds: "kept", section: 0, apps: ["com.microsoft.*"] }, [{ apps: ["com.microsoft.*"] }]);
  await g.fire("app-com.microsoft.VSCode", "mouse_down:right", { bounds: { x: 0, y: 0, width: 40, height: 40 } });
  assert.equal(g.called("openSurface")[0][1].props.keep, null);
  g.unmount();
});

test("view: the app menu's Remove from Rail writes the section's list", async () => {
  const keep = { id: "remove", edit: { block: "rail", key: "sections", value: [{ apps: [] }] } };
  const m = await mount("app-menu", {
    props: { bundle: "com.microsoft.VSCode", name: "Code", running: true, width: 220, keep },
    fakes: { windows: () => [], route: () => null, screens: () => [] },
  });
  assert.match(m.render().text(), /Remove from Rail/);
  assert.doesNotMatch(m.render().text(), /Pin|Unpin/);
  await m.fire("remove", "click");
  assert.deepEqual(m.called("setSetting"), [["sections", [{ apps: [] }], "rail"]]);
  m.unmount();
});

test("view: an apps section shows its list as saved now, not as the rail last drew it", async () => {
  // The rail drew it with an empty list; Code was just kept in section 0.
  const m = await appsIn({ holds: "kept", section: 0, apps: [], claimed: [] }, [{ apps: ["com.microsoft.VSCode"] }, { apps: [], running: true }]);
  assert.ok(m.render().ids().includes("app-com.microsoft.VSCode"));
  m.unmount();
  // And the running apps leave it out at once.
  const r = await appsIn({ holds: "space", section: 1, claimed: [] }, [{ apps: ["com.microsoft.VSCode"] }, { apps: [], running: true }]);
  assert.ok(!r.render().ids().includes("app-com.microsoft.VSCode"));
  r.unmount();
});
