// The Menu Bar mod's bar: its pure geometry (mods/menubar/bar.js), and its
// view in the harness: placed at the top right, growing left with what it
// keeps, its cards and tags below it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
import { placeOf, menuBarHeight, barMetrics, barWidth, barFrame, barRoom, padded, cardBelow, tagBelow, pathDown, BAR_MARGIN, BAR_GAP, MENU_BAR } from "../mods/menubar/bar.js";
import { keepsOpen } from "../mods/popover/pop.js";

// A notched laptop's main screen: a 33 pt menu bar, the Dock hidden.
const screen = { main: true, frame: { x: 0, y: 0, width: 1728, height: 1117 }, visible: { x: 0, y: 33, width: 1728, height: 1084 } };

test("place is the bar unless it's the rail", () => {
  assert.equal(placeOf({}), "bar");
  assert.equal(placeOf({ place: "bar" }), "bar");
  assert.equal(placeOf({ place: "rail" }), "rail");
  assert.equal(placeOf({ place: 3 }), "bar");
  assert.equal(placeOf(null), "bar");
});

test("the bar is as tall as the menu bar, or 24 when it takes no room", () => {
  assert.equal(menuBarHeight(screen), 33);
  assert.equal(menuBarHeight({ ...screen, visible: { ...screen.visible, y: 24 } }), 24);
  assert.equal(menuBarHeight({ ...screen, visible: { ...screen.visible, y: 0 } }), MENU_BAR);
  assert.equal(menuBarHeight(undefined), MENU_BAR);
});

test("glyphs are 16 pt in a 24 pt bar, never over 18", () => {
  assert.equal(barMetrics(24).glyph, 16);
  assert.equal(barMetrics(33).glyph, 18);
  assert.equal(barMetrics(22).glyph, 15);
  const m = barMetrics(24);
  assert.equal(m.cell, 28);
  assert.ok(m.more < m.cell);
});

test("the bar's width is its cells, its padding and its edge", () => {
  assert.equal(barWidth([]), 10);
  assert.equal(barWidth([28, 28, 17]), 83);
});

test("the bar keeps its right edge and grows left", () => {
  const a = barFrame(screen.visible, 100, 33);
  const b = barFrame(screen.visible, 160, 33);
  assert.equal(a.x + a.width, 1728 - BAR_MARGIN);
  assert.equal(b.x + b.width, 1728 - BAR_MARGIN);
  assert.ok(b.x < a.x);
  assert.equal(a.y, 33 + BAR_GAP);
  assert.equal(a.height, 33);
});

test("a rail shown for good on the right pushes the bar left of it", () => {
  const rail = { x: 1660, y: 38, width: 62, height: 1000 };
  const f = barFrame(screen.visible, 100, 33, rail);
  assert.equal(f.x + f.width, 1660 - BAR_MARGIN);
  // One on the left (or lower down) doesn't.
  assert.equal(barFrame(screen.visible, 100, 33, { x: 5, y: 38, width: 62, height: 1000 }).x + 100, 1728 - BAR_MARGIN);
  assert.equal(barFrame(screen.visible, 100, 33, { ...rail, y: 400 }).x + 100, 1728 - BAR_MARGIN);
});

test("the bar's window stays under the menu bar and off the screen's edge", () => {
  const f = barFrame(screen.visible, 100, 33);
  const w = padded(f, barRoom());
  assert.equal(w.y, 33);
  assert.equal(w.x + w.width, 1728);
});

test("a card opens under its icon, on the screen, growing down", () => {
  const anchor = { x: 1650, y: 37, width: 30, height: 31 };
  const { frame, fit } = cardBelow(anchor, screen.visible);
  assert.equal(fit, "start");
  assert.equal(frame.y, 37 + 31 + 6);
  assert.equal(frame.x + frame.width, 1728 - BAR_MARGIN);
  // It covers the icon's width, so the way down to it is under the icon.
  assert.ok(frame.x <= anchor.x && frame.x + frame.width >= anchor.x + anchor.width);
  // Away from the edge, centered on the icon.
  const mid = cardBelow({ ...anchor, x: 800 }, screen.visible).frame;
  assert.equal(mid.x + mid.width / 2, 815);
});

test("a tag shows under its icon, ending where the icon does", () => {
  const anchor = { x: 1650, y: 37, width: 30, height: 31 };
  const t = tagBelow(anchor);
  assert.equal(t.x + t.width, 1680);
  assert.equal(t.y, 74);
});

test("the way to a card runs straight down from the icon", () => {
  const anchor = { x: 1650, y: 37, width: 30, height: 31 };
  const r = pathDown(anchor);
  assert.equal(r.x, 1650);
  assert.equal(r.width, 30);
  assert.equal(r.y, 37);
  assert.ok(r.height > 1000);
});

test("a card below its icon stays open on the way down to it", () => {
  const anchor = { x: 1650, y: 37, width: 30, height: 31 };
  const pop = { ...cardBelow(anchor, screen.visible).frame, height: 200 };
  // In the 6 pt gap, under the icon.
  assert.ok(keepsOpen({ x: 1660, y: 71 }, anchor, pop));
  // In the gap but beside the icon: not on the way.
  assert.ok(!keepsOpen({ x: 1600, y: 71 }, anchor, pop));
  assert.ok(keepsOpen({ x: 1500, y: 150 }, anchor, pop));
  assert.ok(!keepsOpen({ x: 1500, y: 400 }, anchor, pop));
});

// The bar's view: the Menu Bar mod opened as a surface with `bar`.
const A = { id: "com.a|x|0", bundle: "com.a", title: "Alpha" };
const B = { id: "com.b|y|0", bundle: "com.b", title: "Beta" };
const fresh = (...list) => async () => list.map((i) => ({ ...i }));

const bar = (opts = {}) =>
  mount("menubar", {
    props: { place: "surface", bar: true, width: 200, height: 200 },
    settings: { menubar: { keep: ["com.a|x"] }, rail: {}, ...opts.settings },
    shared: opts.shared,
    fakes: { screens: () => [screen], menuBarItems: fresh(A, B), itemMenu: async () => [{ title: "Open", enabled: true, checked: false, index: 0 }], ...opts.fakes },
  });

// The bar's window frame as last set.
const lastFrame = (m) => m.called("setFrame").at(-1)?.[0];

test("the bar shows at the top right, as wide as its kept items and More", async () => {
  const m = await bar();
  await m.advance(33);
  const ids = m.render().ids();
  assert.ok(ids.includes("bar"));
  assert.ok(ids.includes("band-com.a|x"));
  assert.ok(ids.includes("band-more"));
  assert.ok(!ids.includes("band-com.b|y"));
  const w = lastFrame(m);
  const metrics = barMetrics(33);
  const width = barWidth([metrics.cell, metrics.more]);
  // The window: the bar with room around it, its right end at the screen's.
  assert.equal(w.x + w.width, 1728);
  assert.equal(w.width, width + barRoom().left + barRoom().right);
  assert.equal(w.y, 33);
  assert.equal(w.height, 33 + barRoom().top + barRoom().bottom);
  // Not a band in the rail.
  assert.equal(m.state.shared["band:menubar"], undefined);
  // Its read reaches cards.
  assert.deepEqual(m.state.shared["menubar-items"].items.map((i) => i.id), [A.id, B.id]);
  m.unmount();
});

test("keeping another item grows the bar to the left", async () => {
  const m = await bar();
  await m.advance(33);
  const before = lastFrame(m);
  m.state.settings.menubar.keep = ["com.a|x", "com.b|y"];
  await m.advance(33);
  const after = lastFrame(m);
  assert.equal(after.x + after.width, before.x + before.width);
  assert.equal(after.width - before.width, barMetrics(33).cell);
  m.unmount();
});

test("with only More, the bar still shows", async () => {
  const m = await bar({ settings: { menubar: { keep: [] } } });
  await m.advance(33);
  assert.ok(m.render().ids().includes("band-more"));
  assert.deepEqual(m.called("setVisible"), [[true]]);
  m.unmount();
});

test("with place rail (or the mod off) the bar hides and doesn't read", async () => {
  let reads = 0;
  for (const menubar of [{ place: "rail", keep: [] }, { enabled: false, keep: [] }]) {
    const m = await bar({ settings: { menubar }, fakes: { menuBarItems: async () => (reads++, []) } });
    await m.advance(10_000);
    assert.deepEqual(m.called("setVisible"), [[false]]);
    assert.equal(m.called("setFrame").length, 0);
    m.unmount();
  }
  assert.equal(reads, 0);
});

test("the bar doesn't hide with the rail", async () => {
  const m = await bar({ settings: { rail: { hidden: true } } });
  await m.advance(33);
  assert.deepEqual(m.called("setVisible"), [[true]]);
  assert.ok(m.called("menuBarItems").length > 0);
  m.unmount();
});

test("clicks pass through the room around the bar, not the bar", async () => {
  let p = { x: 10, y: 500 };
  const m = await bar({ fakes: { pointer: () => p } });
  await m.advance(33);
  assert.deepEqual(m.called("ignoreMouse").at(-1), [true]);
  p = { x: 1700, y: 50 };
  await m.advance(33);
  assert.deepEqual(m.called("ignoreMouse").at(-1), [false]);
  m.unmount();
});

// An icon's bounds in the bar's window (its room is 24 at the left, 4 on top).
const iconAt = { x: 29, y: 5, width: 30, height: 31 };

test("More opens its card under the bar, with the way down to it", async () => {
  const m = await bar();
  await m.advance(33);
  const w = lastFrame(m);
  await m.fire("band-more", "mouse_move", { bounds: iconAt });
  await m.fire("band-more", "click");
  const [[name, opts]] = m.called("openSurface");
  assert.equal(name, "popover");
  assert.equal(opts.fit, "start");
  assert.equal(opts.props.item, "menubar");
  assert.equal(opts.props.side, "top");
  const anchor = { x: w.x + iconAt.x, y: w.y + iconAt.y, width: iconAt.width, height: iconAt.height };
  assert.deepEqual(opts.props.anchor, anchor);
  assert.equal(opts.frame.y, anchor.y + anchor.height + 6);
  assert.equal(m.state.shared["menubar-pick"].key, "more");
  const path = m.state.shared.aim.path;
  assert.equal(path.x, anchor.x);
  assert.equal(path.width, anchor.width);
  assert.equal(path.y, anchor.y);
  assert.ok(path.height > 1000);
  m.unmount();
});

test("a kept icon's menu opens in its card; right-click manages it; no menu presses it", async () => {
  const m = await bar();
  await m.advance(33);
  await m.fire("band-com.a|x", "mouse_move", { bounds: iconAt });
  await m.fire("band-com.a|x", "click");
  assert.equal(m.called("openSurface")[0][0], "popover");
  assert.equal(m.state.shared["menubar-pick"].item.id, A.id);
  await m.fire("band-com.a|x", "mouse_down:right");
  assert.equal(m.state.shared["menubar-pick"].manage, true);
  m.unmount();

  const n = await bar({ fakes: { itemMenu: async () => null, pressItem: async () => true } });
  await n.advance(33);
  await n.fire("band-com.a|x", "mouse_move", { bounds: iconAt });
  await n.fire("band-com.a|x", "click");
  assert.equal(n.called("openSurface").length, 0);
  assert.deepEqual(n.called("pressItem"), [[A.id]]);
  n.unmount();
});

test("resting on a bar icon shows its tag below it", async () => {
  const m = await bar();
  await m.advance(33);
  const w = lastFrame(m);
  await m.fire("band-com.a|x", "mouse_move", { bounds: iconAt });
  await m.advance(150);
  const [[name, opts]] = m.called("openSurface");
  assert.equal(name, "tag");
  assert.equal(opts.fit, "start");
  assert.equal(opts.props.side, "right");
  assert.equal(opts.props.title, "Alpha");
  assert.equal(opts.frame.y, w.y + iconAt.y + iconAt.height + 6);
  assert.equal(opts.frame.x + opts.frame.width, w.x + iconAt.x + iconAt.width);
  m.unmount();
});

test("a routed icon in the bar gets the bar's sizes", async () => {
  const W = { id: "com.apple.menuextra.wifi|wifi|0", bundle: "com.apple.menuextra.wifi", title: "Wi-Fi, connected, 3 bars" };
  const m = await bar({
    settings: { menubar: { keep: ["com.apple.menuextra.wifi"] } },
    fakes: { menuBarItems: fresh(W), route: (_names, place) => (place === "menuBarIcon" ? "wifi" : null) },
  });
  await m.advance(33);
  const [face] = m.render().findAll((e) => e.kind === "mod" && e.mod === "wifi");
  assert.equal(face.props.place, "menubar");
  assert.equal(face.props.size, 18);
  assert.equal(face.props.height, 31);
  assert.equal(face.props.side, "top");
  assert.equal(face.props.wide, false);
  m.unmount();
});

test("with no screen yet, the bar's window lets clicks through", async () => {
  const m = await bar({ fakes: { screens: () => [] } });
  assert.deepEqual(m.called("ignoreMouse"), [[true]]);
  assert.equal(m.called("setFrame").length, 0);
  m.unmount();
});
