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
  const saved = m.called("setSetting").filter(([k]) => k === "icon_size");
  assert.ok(saved.length >= 1);
  m.unmount();
});

test("a wide setting left from before is ignored: the length applies and the ends drag", async () => {
  const m = await rail({ settings: { rail: { wide: true, length: 300, items: [] }, windows: { pinned: ["com.x.a"] } } });
  assert.equal(m.view.frame.width, 62);
  assert.equal(m.view.frame.height, 300);
  const root = m.render();
  const ids = root.ids();
  assert.ok(ids.includes("length-start") && ids.includes("length-end"));
  // Sections get no wide prop.
  assert.ok(root.findAll((e) => e.kind === "mod").every((e) => !("wide" in e.props)));
  // The edge still sizes the icons, and never writes wide.
  let p = { x: 50, y: 400 };
  const d = await rail({ settings: { rail: { wide: true, items: [] }, windows: {} }, fakes: { pointer: () => p } });
  await d.fire("resize", "mouse_down:left");
  p = { x: 400, y: 400 };
  await d.fire(d.render(), "window_mouse_move");
  await d.fire(d.render(), "window_mouse_up:left");
  assert.ok(d.called("setSetting").some(([k, v]) => k === "icon_size" && v === 64));
  assert.ok(!d.called("setSetting").some(([k]) => k === "wide"));
  m.unmount();
  d.unmount();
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
  const m = await rail({ settings: { rail: { side: "left", items: ["trash"] }, windows: {} } });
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

// The rail's right-click menu outside its apps: Add Section, Remove Section.
const menuOpened = (m) => {
  const opened = m.called("openSurface").filter(([n]) => n === "app-menu");
  assert.equal(opened.length, 1);
  return opened[0][1];
};

test("right-click on empty space in an apps section: Add Section and Remove Section, in the app menu", async () => {
  const sections = [{ apps: ["a.b.c"], name: "Work" }, { apps: [], running: true }, { items: ["trash"] }];
  const m = await rail({ settings: { rail: { side: "right", sections }, windows: {} }, fakes: { pointer: () => ({ x: 1400, y: 300 }) } });
  await m.fire("scroll-s0-kept", "mouse_down:right");
  const opts = menuOpened(m);
  assert.equal(opts.key, "app-menu");
  assert.deepEqual(opts.props.section.add.value, [sections[0], { apps: [] }, sections[1], sections[2]]);
  assert.deepEqual(opts.props.section.remove.value, [sections[1], sections[2]]);
  // Beside the pointer, toward the screen's middle.
  assert.equal(opts.frame.y, 300);
  assert.ok(opts.frame.x < m.view.frame.x);
  assert.ok(m.cx.stopped > 0);
  m.unmount();
});

test("right-click in the running section, on a line, or on an item: Add Section only", async () => {
  const sections = [{ apps: ["a.b.c"] }, { apps: [], running: true }, { items: ["trash"] }];
  const opened = async (which) => {
    const m = await rail({ settings: { rail: { sections }, windows: {} } });
    await m.fire(which, "mouse_down:right");
    const { section } = menuOpened(m).props;
    m.unmount();
    return section;
  };
  // The running section's kept apps and its running apps.
  for (const which of ["scroll-s1-kept", "scroll-s1-running"]) {
    const s = await opened(which);
    assert.deepEqual(s.add.value, [sections[0], sections[1], { apps: [] }, sections[2]], which);
    assert.equal(s.remove, null, which);
  }
  // The line after Work (it drags too): after Work.
  const line = await opened("drag-line-1");
  assert.deepEqual(line.add.value, [sections[0], { apps: [] }, sections[1], sections[2]]);
  assert.equal(line.remove, null);
  // The line before the items: after the running section, before the items.
  const last = await opened("div-line-2");
  assert.deepEqual(last.add.value, [sections[0], sections[1], { apps: [] }, sections[2]]);
  // An item: before the items, never after.
  const item = await opened("card-trash");
  assert.deepEqual(item.add.value, [sections[0], sections[1], { apps: [] }, sections[2]]);
  assert.equal(item.remove, null);
});

test("without sections, Add Section writes the default out, as shown, with the new section in it", async () => {
  const pinned = ["com.apple.iCal", "com.apple.finder"];
  const m = await rail({ settings: { rail: { pinned_size: 82, items: ["trash", "preferences"] }, windows: { pinned } } });
  const before = modsOf(m.render()).map((e) => [e.key, e.props.apps ?? null]);
  await m.fire("div-line-1", "mouse_down:right");
  const { section } = menuOpened(m).props;
  assert.equal(section.remove, null);
  assert.deepEqual(section.add, { block: "rail", key: "sections", value: [{ apps: pinned, running: true, size: 82 }, { apps: [] }, { items: ["trash", "preferences"] }] });
  // Written as the menu would, the rail shows what it did, the new section between.
  m.state.settings.rail.sections = section.add.value;
  const after = modsOf(m.render()).map((e) => [e.key, e.props.apps ?? null]);
  assert.deepEqual(after, [before[0], before[1], ["s1-kept", []], ...before.slice(2)]);
  m.unmount();
});

test("an empty sections list is the default: the first edit replaces it with the default written out", async () => {
  const m = await rail({ settings: { rail: { sections: [], items: ["trash"] }, windows: { pinned: ["a.b.c"] } } });
  await m.fire("scroll-s0-kept", "mouse_down:right");
  assert.deepEqual(menuOpened(m).props.section.add.value, [{ apps: ["a.b.c"], running: true }, { apps: [] }, { items: ["trash"] }]);
  m.unmount();
});

test("sections that aren't a list: no menu (the rail won't overwrite them)", async () => {
  const m = await rail({ settings: { rail: { sections: { apps: [] }, items: ["trash"] }, windows: { pinned: ["a.b.c"] } } });
  await m.fire("scroll-s0-kept", "mouse_down:right");
  assert.equal(m.called("openSurface").filter(([n]) => n === "app-menu").length, 0);
  m.unmount();
});

test("the app menu as the section menu: its entries, and each writes its edit", async () => {
  const add = { block: "rail", key: "sections", value: [{ apps: [] }, { apps: [], running: true }] };
  const remove = { block: "rail", key: "sections", value: [{ apps: [], running: true }] };
  const menu = (section) => mount("app-menu", { props: { section, width: 220 }, fakes: { windows: () => [], route: () => null, screens: () => [] } });
  const m = await menu({ add, remove });
  assert.deepEqual(m.render().findAll((e) => e.idOf === "add-section" || e.idOf === "remove-section").map((e) => e.text()), ["Add Section", "Remove Section"]);
  assert.doesNotMatch(m.render().text(), /Show in Finder|Quit/);
  await m.fire("remove-section", "click");
  assert.deepEqual(m.called("setSetting"), [["sections", remove.value, "rail"]]);
  assert.equal(m.called("closeWindow").length, 1);
  // It doesn't look the missing app up.
  assert.equal(m.called("route").length, 0);
  m.unmount();
  const a = await menu({ add, remove: null });
  assert.ok(!a.render().ids().includes("remove-section"));
  await a.fire("add-section", "click");
  assert.deepEqual(a.called("setSetting"), [["sections", add.value, "rail"]]);
  a.unmount();
});

// An empty section's drop zone.
const emptyIn = (props, sections, fakes = {}) =>
  mount("apps", {
    props: { icon: 40, side: "left", frame: { x: 0, y: 0, width: 100, height: 900 }, holds: "kept", ...props },
    settings: { rail: { sections }, windows: {} },
    fakes: { apps: () => APPS, windows: () => [], appIcon: () => null, appOrder: () => [], route: () => null, tileOf: () => null, ...fakes },
  });

test("view: an empty apps section shows a drop zone; once it holds an app, it goes", async () => {
  const sections = [{ apps: [] }, { apps: [], running: true }];
  const m = await emptyIn({ section: 0, running: false, apps: [] }, sections);
  assert.ok(m.render().ids().includes("drop-zone"));
  m.unmount();
  const full = await emptyIn({ section: 0, running: false, apps: [] }, [{ apps: ["com.microsoft.VSCode"] }, { apps: [], running: true }]);
  const ids = full.render().ids();
  assert.ok(ids.includes("app-com.microsoft.VSCode") && !ids.includes("drop-zone"));
  full.unmount();
  // The running section's kept part isn't an empty section.
  const run = await emptyIn({ section: 1, running: true, apps: [] }, sections);
  assert.ok(!run.render().ids().includes("drop-zone"));
  run.unmount();
});

test("view: dragging an app over the empty section's zone makes it the drop; letting go keeps the app there", async () => {
  const sections = [{ apps: [] }, { apps: [], running: true }];
  // The empty section sees the drag come over it.
  const drag = { bundle: "com.microsoft.VSCode", pinned: false, holds: "space", section: 1, from: "1:space", out: false };
  const zone = await emptyIn({ section: 0, running: false, apps: [] }, sections);
  zone.state.shared["app-drag"] = drag;
  await zone.fire("apps-kept-0", "mouse_move", { bounds: { x: 0, y: 0, width: 62, height: 40 }, position: { x: 30, y: 20 } });
  assert.deepEqual(zone.state.shared["app-drop"], { group: "0:kept", section: 0, holds: "kept", slot: 0, shown: [] });
  await zone.advance(33);
  // Lit, in the gap's place: one zone, no extra gap.
  const ids = zone.render().ids();
  assert.ok(ids.includes("drop-zone") && !ids.includes("gap"));
  zone.unmount();
  // The running apps, where the drag started, let go over the rail.
  let p = { x: 30, y: 100, buttons: 1 };
  const from = await emptyIn({ holds: "space", section: 1, claimed: [] }, sections, { windows: () => [{ id: 1, pid: 1, bundle: "com.microsoft.VSCode", title: "x" }], pointer: () => p, openSurface: () => {} });
  await from.fire("app-com.microsoft.VSCode", "mouse_down:left");
  p = { x: 30, y: 60, buttons: 1 };
  await from.advance(33);
  assert.equal(from.state.shared["app-drag"].bundle, "com.microsoft.VSCode");
  from.state.shared["app-drop"] = { group: "0:kept", section: 0, holds: "kept", slot: 0, shown: [] };
  p = { x: 30, y: 60, buttons: 0 };
  await from.advance(33);
  assert.deepEqual(from.called("setSetting"), [["sections", [{ apps: ["com.microsoft.VSCode"] }, { apps: [], running: true }], "rail"]]);
  from.unmount();
});

test("right-click on an item cancels its pending card; a mod section that fits what it draws has the menu too", async () => {
  const sections = [{ apps: [], running: true }, { mod: "free" }, { items: ["trash"] }];
  const m = await rail({ settings: { rail: { sections }, windows: {} } });
  await m.fire("card-trash", "mouse_move", { bounds });
  await m.fire("card-trash", "mouse_down:right");
  await m.advance(500);
  assert.equal(m.called("openSurface").filter(([n]) => n === "popover").length, 0);
  assert.equal(menuOpened(m).props.section.remove, null);
  m.unmount();
  const c = await rail({ settings: { rail: { sections }, windows: {} } });
  await c.fire("clip-s1-free", "mouse_down:right");
  const { section } = menuOpened(c).props;
  assert.deepEqual(section.add.value, [sections[0], sections[1], { apps: [] }, sections[2]]);
  assert.equal(section.remove, null);
  c.unmount();
});

// A launchable mod's app (its tile's bundle id) kept in a section, as any
// app is: its own icon from its bundle, a running dot while its tile is
// open, a click opening it (or bringing its window forward).
const MOD_APP = "dev.irrg.managr.tile.wifi";
const modAppIn = (props, { running = false, sections = [{ apps: [MOD_APP] }, { apps: [], running: true }] } = {}) =>
  mount("apps", {
    props: { icon: 40, side: "left", frame: { x: 0, y: 0, width: 100, height: 900 }, ...props },
    settings: { rail: { sections }, windows: {} },
    fakes: {
      apps: () => (running ? [{ name: "Wi-Fi", bundle: MOD_APP, helper: false, active: false, hidden: false }] : []),
      windows: () => (running ? [{ id: 7, pid: 70, bundle: MOD_APP, app: "Wi-Fi", title: "Managr · Wi-Fi", focused: false, minimized: false }] : []),
      appIcon: (b, size) => `app-icons/${b}@${size}.png`,
      appName: () => "Wi-Fi",
      appOrder: () => [],
      route: () => null,
      tileOf: () => {
        throw new Error("a tile's app is an app: no window-title lookup");
      },
    },
  });

test("view: a kept mod app shows its own icon, opens on a click, and has a dot while its tile is open", async () => {
  let m = await modAppIn({ holds: "kept", section: 0, apps: [MOD_APP] });
  let el = m.render().find(`app-${MOD_APP}`);
  assert.ok(el, "shown though not running");
  assert.deepEqual(el.findAll((e) => e.kind === "image").map((e) => e.path), [`app-icons/${MOD_APP}@40.png`]);
  assert.equal(el.kids.length, 1, "no running dot");
  await m.fire(`app-${MOD_APP}`, "click");
  assert.deepEqual(m.called("activateApp"), [[MOD_APP]]);
  m.unmount();

  m = await modAppIn({ holds: "kept", section: 0, apps: [MOD_APP] }, { running: true });
  el = m.render().find(`app-${MOD_APP}`);
  assert.equal(el.kids.length, 2, "the running dot");
  await m.fire(`app-${MOD_APP}`, "click");
  assert.deepEqual(m.called("raiseWindow"), [[7]]);
  assert.deepEqual(m.called("activateApp"), []);
  // Its menu offers Remove from Rail, as for any kept app.
  await m.fire(`app-${MOD_APP}`, "mouse_down:right", { bounds: { x: 0, y: 0, width: 40, height: 40 } });
  assert.equal(m.called("openSurface")[0][1].props.keep.id, "remove");
  m.unmount();
});

test("view: a running tile's app shows once, in the section that keeps it, not among the running apps", async () => {
  const m = await modAppIn({ holds: "space", section: 1, claimed: [MOD_APP] }, { running: true });
  assert.equal(m.render().find(`app-${MOD_APP}`), null);
  m.unmount();
  // Not kept: it's among the running apps, by its bundle id, keepable.
  const r = await modAppIn({ holds: "space", section: 1, claimed: [] }, { running: true, sections: [{ apps: [] }, { apps: [], running: true }] });
  assert.ok(r.render().find(`app-${MOD_APP}`));
  await r.fire(`app-${MOD_APP}`, "mouse_down:right", { bounds: { x: 0, y: 0, width: 40, height: 40 } });
  assert.equal(r.called("openSurface")[0][1].props.keep.id, "keep");
  r.unmount();
});
