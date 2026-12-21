// Views in the harness: the rail's item cards, the spaces' tags and the
// popover's closing grace, and the path to the menu bar's card that they
// let the pointer pass along.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";

const screen = { main: true, visible: { x: 0, y: 0, width: 1440, height: 900 } };
const bounds = { x: 6, y: 700, width: 40, height: 40 };
// The menu bar's card is open, with its path straight off the rail at y 900–940.
const aimed = { aim: { mod: "popover", path: { x: 0, y: 900, width: 100000, height: 40 } } };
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

test("resting on an item opens its card, lit, with no path", async () => {
  const m = await rail({ shared: { ...aimed } });
  await m.fire("card-trash", "mouse_move", { bounds });
  assert.equal(m.called("openSurface").length, 0);
  await m.advance(150);
  const [[name, opts]] = m.called("openSurface");
  assert.equal(name, "popover");
  assert.equal(opts.props.item, "trash");
  assert.equal(m.state.shared.lit, "trash");
  assert.equal(m.state.shared.aim, null);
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

test("on the path to the menu bar's card, items let the pointer pass", async () => {
  const m = await rail({ shared: { ...aimed }, fakes: { openSurfaceKey: popoverOpen, pointer: () => ({ x: 20, y: 920 }) } });
  await m.fire("card-trash", "mouse_move", { bounds });
  await m.advance(500);
  assert.equal(m.called("openSurface").length, 0);
  // A click still opens it, where the pointer last rested.
  await m.fire("card-trash", "click");
  assert.equal(m.called("openSurface")[0][1].props.item, "trash");
  m.unmount();
});

test("off the path, items take over the menu bar's card once rested on", async () => {
  const m = await rail({ shared: { ...aimed }, fakes: { openSurfaceKey: popoverOpen, pointer: () => ({ x: 20, y: 720 }) } });
  await m.fire("card-trash", "mouse_move", { bounds });
  assert.equal(m.called("openSurface").length, 0);
  await m.advance(500);
  assert.equal(m.called("openSurface").length, 1);
  m.unmount();
});

test("brushing an item on the way to the menu bar's card doesn't take over", async () => {
  let p = { x: 20, y: 720 };
  const m = await rail({ shared: { ...aimed }, fakes: { openSurfaceKey: popoverOpen, pointer: () => p } });
  await m.fire("card-trash", "mouse_move", { bounds });
  p = { x: 300, y: 300 }; // gone on, into the card
  await m.advance(500);
  assert.equal(m.called("openSurface").length, 0);
  m.unmount();
});

test("a band item is drawn as its mod, without a card spot", async () => {
  const m = await rail({ settings: { rail: { items: ["menubar", "trash"] }, menubar: { place: "rail" }, windows: {} }, shared: { "band:menubar": true } });
  await m.advance(33);
  const tree = m.render();
  assert.ok(!tree.ids().includes("card-menubar"));
  assert.ok(tree.ids().includes("card-trash"));
  assert.ok(tree.findAll((e) => e.kind === "mod" && e.mod === "menubar").length === 1);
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
    fakes: { spaces: () => spaceList, managed: () => false, ...opts.fakes },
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

test("a space's tag waits on the path to the menu bar's card", async () => {
  const m = await spaces({ shared: { ...aimed }, fakes: { openSurfaceKey: popoverOpen, pointer: () => ({ x: 20, y: 920 }) } });
  await m.fire("space-1", "mouse_move", { bounds });
  await m.advance(500);
  assert.equal(m.called("openSurface").length, 0);
  m.unmount();
});

test("a space's tag waits only while the menu bar's card is the open one", async () => {
  const m = await spaces({ shared: { ...aimed }, fakes: { openSurfaceKey: () => "calendar", pointer: () => ({ x: 20, y: 920 }) } });
  await m.fire("space-1", "mouse_move", { bounds });
  await m.advance(150);
  assert.equal(m.called("openSurface").length, 1);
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

test("with the Menu Bar mod's place the bar, the rail leaves its band out", async () => {
  for (const menubar of [{}, { place: "bar" }]) {
    const m = await rail({ settings: { rail: { items: ["menubar", "trash"] }, menubar, windows: {} }, shared: { "band:menubar": true } });
    await m.advance(33);
    const tree = m.render();
    assert.equal(tree.findAll((e) => e.kind === "mod" && e.mod === "menubar").length, 0);
    assert.ok(tree.ids().includes("card-trash"));
    // Your list stays as it is.
    assert.deepEqual(m.state.settings.rail.items, ["menubar", "trash"]);
    m.unmount();
  }
});

test("a band in the rail has a line between it and the items after it", async () => {
  const m = await rail({ settings: { rail: { items: ["menubar", "trash", "preferences"] }, menubar: { place: "rail" }, windows: {} }, shared: { "band:menubar": true } });
  await m.advance(33);
  const ids = m.render().ids();
  assert.ok(ids.includes("line-band-1"));
  // Not between two plain items.
  assert.ok(!ids.includes("line-band-2"));
  m.unmount();
});

test("the rail tells the bar where it is, only while it shows for good", async () => {
  const m = await rail();
  assert.ok(m.state.shared["rail:frame"]);
  m.unmount();
  const n = await rail({ settings: { rail: { items: [], autohide: true }, windows: {} } });
  assert.equal(n.state.shared["rail:frame"], null);
  n.unmount();
});
