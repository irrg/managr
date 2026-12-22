// Views in the harness: the rail's item cards, the spaces' tags and the
// popover's closing grace.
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

const withSpaces = { provider: (k) => (k === "spaces" ? "spaces" : null) };

test("storeys: the spaces and the items side by side across a thick rail", async () => {
  const m = await rail({ settings: { rail: { icon_size: 64, small_icons: "storeys", items: ["trash", "preferences"] }, windows: {} }, fakes: withSpaces });
  const ids = m.render().ids();
  assert.ok(ids.includes("storeys"));
  assert.ok(ids.includes("card-trash") && ids.includes("card-preferences"));
  // The items aren't at the rail's end as well.
  assert.ok(!ids.includes("line-items"));
  m.unmount();
  // Too thin for two across: a row, the items at the end.
  const n = await rail({ settings: { rail: { icon_size: 40, small_icons: "storeys", items: ["trash"] }, windows: {} } });
  assert.ok(!n.render().ids().includes("storeys"));
  n.unmount();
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
  await m.fire("scroll-pinned", "size_change", { width: 240, height: 208 });
  await m.fire("scroll-space", "size_change", { width: 240, height: 392 });
  assert.equal(m.view.pinnedSize(), null);
  // In 300, they fall back to pinned_size.
  await m.fire("scroll-space", "size_change", { width: 240, height: 92 });
  assert.equal(m.view.pinnedSize(), 82);
  assert.equal(m.view.trim, 0);
  m.unmount();
});

// Spaces.
const spaceList = [
  { index: 0, name: "One", is_active: true },
  { index: 1, name: "Two", is_active: false },
];
const spaces = (opts = {}) =>
  mount("spaces", {
    props: { frame: { x: 0, y: 0 }, side: "left", icon: 40 },
    settings: { windows: { spaces: [{ name: "Mail" }] } },
    ...opts,
    fakes: { spaces: () => spaceList, managed: () => false, provider: () => "spaces", ...opts.fakes },
  });

test("spaces turn window management on once", async () => {
  const m = await spaces();
  await m.advance(1000);
  assert.deepEqual(m.called("setManaged"), [[true]]);
  m.unmount();
});

test("resting on a space shows its tag; a click switches", async () => {
  const m = await spaces();
  await m.fire("space-1", "mouse_move", { bounds });
  await m.advance(150);
  const [[name, opts]] = m.called("openSurface");
  assert.equal(name, "tag");
  assert.equal(opts.key, "popover");
  await m.fire("space-1", "click");
  assert.deepEqual(m.called("switchSpace"), [[1]]);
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
  const m = await rail({ fakes: { provider: (k) => (k === "spaces" && on ? "spaces" : null) } });
  let root = m.render();
  assert.ok(modKeys(root).includes("spaces"));
  assert.ok(root.ids().includes("line-spaces"));
  // Switched off live (Preferences): drawn again within a second, without.
  on = false;
  const before = m.cx.notified;
  await m.advance(1000);
  assert.ok(m.cx.notified > before);
  root = m.render();
  assert.ok(!modKeys(root).includes("spaces"));
  assert.ok(!root.ids().includes("line-spaces"));
  // The apps here and the items stay.
  assert.ok(modKeys(root).includes("space") && modKeys(root).includes("pinned"));
  assert.ok(root.ids().includes("card-trash") && root.ids().includes("line-items"));
  // And back on.
  on = true;
  await m.advance(1000);
  assert.ok(modKeys(m.render()).includes("spaces"));
  m.unmount();
});

test("without a provider the rail is a Dock: no spaces, no engine talk", async () => {
  const m = await rail({
    settings: { rail: { side: "left", wide: true, items: ["trash"] }, windows: {} },
    fakes: { windowEngineStatus: () => "Waiting for the window engine" },
  });
  const root = m.render();
  assert.ok(!modKeys(root).includes("spaces"));
  assert.ok(!root.ids().includes("line-spaces"));
  assert.doesNotMatch(root.text(), /engine|space/i);
  m.unmount();
  // With one, the engine's trouble shows on the wide rail as before.
  const n = await rail({ settings: { rail: { side: "left", wide: true, items: ["trash"] }, windows: {} }, fakes: { ...withSpaces, windowEngineStatus: () => "Waiting for the window engine" } });
  assert.match(n.render().text(), /Waiting for the window engine/);
  n.unmount();
});

test("storeys without the spaces: the items in a row at the end", async () => {
  const m = await rail({
    settings: { rail: { icon_size: 64, small_icons: "storeys", items: ["trash", "preferences"] }, windows: {} },
  });
  const root = m.render();
  assert.ok(!root.ids().includes("storeys"));
  assert.ok(root.ids().includes("line-items") && root.ids().includes("card-trash"));
  assert.ok(!modKeys(root).includes("spaces"));
  m.unmount();
});

test("an item whose mod is switched off isn't drawn", async () => {
  const m = await rail({ fakes: { modEnabled: (n) => n !== "trash" } });
  const ids = m.render().ids();
  assert.ok(!ids.includes("card-trash"));
  assert.ok(ids.includes("card-preferences"));
  m.unmount();
});
