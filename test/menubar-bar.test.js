// The Menu Bar mod's bar: its pure geometry (mods/menubar/bar.js), and its
// view in the harness: on the menu bar over the items drawn there, growing
// left with what it keeps, never over the front app's menus, its cards and
// tags below it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
import { placeOf, menuBarHeight, barHeight, barMetrics, barWidth, itemsLeft, itemsRight, barOnMenuBar, cardBelow, tagBelow, pathDown, BAR_MARGIN, BAR_PAD, MENUS_GAP, MENU_BAR, CORNER, BAR_EDGE } from "../mods/menubar/bar.js";
import { keepsOpen } from "../mods/popover/pop.js";

// A notched laptop's main screen: a 33 pt menu bar, the Dock hidden.
const screen = { main: true, frame: { x: 0, y: 0, width: 1728, height: 1117 }, visible: { x: 0, y: 33, width: 1728, height: 1084 } };
// An item drawn in its menu bar at `x`.
const drawn = (x, width = 30) => ({ id: `d${x}`, bundle: `com.d${x}`, frame: { x, y: 0, width, height: 33 }, hidden: false });
// The clock, the rightmost item drawn: it ends at 1700, 28 pt short of the
// screen's edge (the privacy indicator's corner).
const clock = () => drawn(1620, 80);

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
  // The menu bar's own height first (it takes no room while it hides itself).
  const auto = { ...screen, visible: { ...screen.visible, y: 0 } };
  assert.equal(barHeight(auto, { frame: { x: 0, y: 0, width: 1728, height: 33 }, shown: true }), 33);
  assert.equal(barHeight(screen, null), 33);
  assert.equal(barHeight(screen, { frame: { height: 0 } }), 33);
});

test("a 24 pt bar in a 33 pt menu bar, with 16 pt glyphs 10 pt apart", () => {
  const m = barMetrics(33);
  assert.equal(m.pill, 24);
  assert.equal(m.glyph, 16);
  assert.equal(m.cell - m.glyph, 10);
  assert.ok(m.more < m.cell);
  // A lower menu bar: the bar 4 pt short of it, glyphs still 16.
  assert.equal(barMetrics(24).pill, 20);
  assert.equal(barMetrics(24).glyph, 16);
  assert.equal(barMetrics(20).glyph, 12);
});

test("the bar's content is its cells and the room inside its ends", () => {
  assert.equal(barWidth([]), 2 * (BAR_PAD + BAR_EDGE));
  assert.equal(barWidth([28, 28, 17]), 73 + 2 * (BAR_PAD + BAR_EDGE));
});

test("the leftmost drawn item counts, not switched-off ones or ones elsewhere", () => {
  const low = drawn(1300);
  low.frame.y = 400;
  const items = [drawn(1500), drawn(1400), { ...drawn(900), hidden: true }, { ...drawn(0), frame: { x: 0, y: 0, width: 0, height: 0 } }, drawn(-200), low];
  assert.equal(itemsLeft(items, screen, 33), 1400);
  assert.equal(itemsLeft([], screen, 33), null);
});

test("the rightmost drawn item's right end counts", () => {
  assert.equal(itemsRight([drawn(1450), clock(), { ...drawn(1710), hidden: true }], screen, 33), 1700);
  assert.equal(itemsRight([], screen, 33), null);
});

test("the bar covers the menu bar from its leftmost item to the clock's right end", () => {
  const { frame, short } = barOnMenuBar({ screen, height: 33, pill: 24, items: [drawn(1600), drawn(1450)], menus: null, content: 100 });
  // Centred in the menu bar, ending 2 pt past the rightmost item.
  assert.deepEqual(frame, { x: 1450, y: 5, width: 1632 - 1450, height: 24 });
  assert.equal(short, false);
});

test("the bar covers the clock and leaves the corner right of it clear", () => {
  const { frame } = barOnMenuBar({ screen, height: 33, pill: 24, items: [drawn(1450), clock()], menus: null, content: 100 });
  const right = frame.x + frame.width;
  // Nothing of the clock peeks out.
  assert.ok(right >= 1700);
  assert.equal(right, 1702);
  // The privacy indicator's corner, right of the clock, stays clear.
  assert.ok(right < 1728 - 4 && 1728 - right >= 26);
  // An item reaching the edge: the bar still stops 4 pt short of it.
  const edge = barOnMenuBar({ screen, height: 33, items: [drawn(1690, 38)], menus: null, content: 100 }).frame;
  assert.equal(edge.x + edge.width, 1728 - 4);
});

test("the bar is at least as wide as what it holds, growing left", () => {
  const a = barOnMenuBar({ screen, height: 33, items: [clock()], menus: null, content: 100 }).frame;
  const b = barOnMenuBar({ screen, height: 33, items: [clock()], menus: null, content: 160 }).frame;
  assert.equal(a.x + a.width, 1702);
  assert.equal(b.x + b.width, 1702);
  assert.equal(a.x, 1602);
  assert.equal(b.x, 1542);
  // No items drawn: just its content, CORNER short of the screen's edge.
  const none = barOnMenuBar({ screen, height: 33, items: [], menus: null, content: 90 }).frame;
  assert.equal(none.x + none.width, 1728 - CORNER);
  assert.equal(none.x, 1638 - CORNER);
});

test("the bar stops short of the front app's menus, and says so", () => {
  const menus = { x: 0, y: 0, width: 700, height: 33, bundle: "com.x" };
  const near = barOnMenuBar({ screen, height: 33, items: [drawn(600), clock()], menus, content: 100 });
  assert.equal(near.frame.x, 700 + MENUS_GAP);
  assert.equal(near.frame.x + near.frame.width, 1702);
  assert.equal(near.short, true);
  const far = barOnMenuBar({ screen, height: 33, items: [drawn(900), clock()], menus, content: 100 });
  assert.equal(far.frame.x, 900);
  assert.equal(far.short, false);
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

// An icon's bounds in the bar's window.
const iconAt = { x: 29, y: 0, width: 30, height: 33 };

// The bar's view: the Menu Bar mod opened as a surface with `bar`.
const A = { id: "com.a|x|0", bundle: "com.a", title: "Alpha" };
const B = { id: "com.b|y|0", bundle: "com.b", title: "Beta" };
// The clock, drawn at the menu bar's right end.
const CLOCK = { id: "com.apple.controlcenter|Clock|0", bundle: "com.apple.controlcenter", title: "Clock", frame: { x: 1620, y: 0, width: 80, height: 33 } };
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

test("the bar shows on the menu bar at the right: More, a divider, its kept items", async () => {
  const m = await bar();
  await m.advance(33);
  const ids = m.render().ids();
  assert.ok(ids.includes("bar"));
  assert.ok(ids.includes("band-com.a|x"));
  assert.ok(ids.includes("band-more"));
  assert.ok(!ids.includes("band-com.b|y"));
  const w = lastFrame(m);
  const metrics = barMetrics(33);
  const width = barWidth([metrics.more, metrics.divider, metrics.cell]);
  // The window is the bar: centred in the menu bar; with no item's frame
  // known, its right end CORNER short of the screen's.
  assert.equal(w.x + w.width, 1728 - CORNER);
  assert.equal(w.width, width);
  assert.equal(w.y, 5);
  assert.equal(w.height, 24);
  // More first, then the divider, then the kept item.
  const order = ids.filter((i) => ["band-more", "bar-divider", "band-com.a|x"].includes(i));
  assert.deepEqual(order, ["band-more", "bar-divider", "band-com.a|x"]);
  // Over the menu bar's items.
  assert.ok(m.called("overMenuBar").length > 0);
  assert.ok(m.called("overMenuBar").every(([over]) => over === true));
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

test("the bar reaches left over the items drawn in the menu bar", async () => {
  const C = { id: "com.c||0", bundle: "com.c", title: "Gamma", frame: { x: 1400, y: 0, width: 30, height: 33 } };
  const m = await bar({ fakes: { menuBarItems: fresh(A, B, C, CLOCK) } });
  await m.advance(33);
  await m.advance(33);
  const w = lastFrame(m);
  assert.equal(w.x, 1400);
  // To the clock's right end and 2 pt past it.
  assert.equal(w.x + w.width, 1702);
  m.unmount();
});

test("the bar stops short of the front app's menus and logs it once", async () => {
  const C = { id: "com.c||0", bundle: "com.c", title: "Gamma", frame: { x: 500, y: 0, width: 30, height: 33 } };
  const m = await bar({ fakes: { menuBarItems: fresh(A, B, C), appMenus: async () => ({ x: 0, y: 0, width: 600, height: 33, bundle: "com.front" }) } });
  await m.advance(1100);
  await m.advance(300);
  const w = lastFrame(m);
  assert.equal(w.x, 600 + MENUS_GAP);
  const logs = m.called("log");
  assert.equal(logs.length, 1);
  assert.match(logs[0][0], /com\.front/);
  m.unmount();
});

test("a failed read of the front app's menus forgets the last app's", async () => {
  const C = { id: "com.c||0", bundle: "com.c", title: "Gamma", frame: { x: 500, y: 0, width: 30, height: 33 } };
  let fail = false;
  const m = await bar({ fakes: { menuBarItems: fresh(A, B, C, CLOCK), appMenus: async () => { if (fail) throw new Error("no access"); return { x: 0, y: 0, width: 600, height: 33, bundle: "com.front" }; } } });
  await m.advance(1400);
  assert.equal(lastFrame(m).x, 600 + MENUS_GAP);
  fail = true;
  await m.advance(1400);
  assert.equal(lastFrame(m).x, 500);
  m.unmount();
});

test("the bar hides while the menu bar does, and comes back with it", async () => {
  let shown = true;
  const m = await bar({ fakes: { menuBar: () => ({ frame: { x: 0, y: 0, width: 1728, height: 33 }, shown }) } });
  await m.advance(33);
  shown = false;
  await m.advance(300);
  shown = true;
  await m.advance(300);
  assert.deepEqual(m.called("setVisible"), [[true], [false], [true]]);
  m.unmount();
});

test("clicks pass through the bar while Managr clicks an item under it", async () => {
  let p = { x: 1700, y: 10 };
  let through = null;
  let atPress = null;
  const m = await bar({
    fakes: {
      pointer: () => p,
      itemMenu: async () => null,
      ignoreMouse: (t) => (through = t),
      pressItem: async () => ((atPress = through), true),
    },
  });
  await m.advance(33);
  assert.equal(through, false);
  // Pressed from the bar: through while the press runs, and a moment after.
  await m.fire("band-com.a|x", "mouse_move", { bounds: iconAt });
  await m.fire("band-com.a|x", "click");
  assert.equal(atPress, true);
  await m.advance(33);
  assert.equal(through, true);
  await m.advance(600);
  assert.equal(through, false);
  // Managr clicking for another (a card's press, a peek): through too.
  p = { x: 1700, y: 10, synthetic: true };
  await m.advance(33);
  assert.equal(through, true);
  m.unmount();
});

test("clicks pass through around the bar, not the bar", async () => {
  let p = { x: 10, y: 500 };
  const m = await bar({ fakes: { pointer: () => p } });
  await m.advance(33);
  assert.deepEqual(m.called("ignoreMouse").at(-1), [true]);
  p = { x: 1700, y: 10 };
  await m.advance(33);
  assert.deepEqual(m.called("ignoreMouse").at(-1), [false]);
  m.unmount();
});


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
  assert.equal(face.props.size, 16);
  assert.equal(face.props.height, 24);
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

test("the bar reaches over items drawn but not listed (Managr's own, the protection indicator)", () => {
  // Measured on macOS 27.3, a 1728 pt screen: listed, only Control Center
  // and the clock; drawn too, Managr's item at 1506.5 and the indicator
  // at 1471.5. Without them the bar began at Control Center (1549).
  const items = [{ frame: { x: 1548.5, y: 0, width: 26, height: 33 } }, { frame: { x: 1590.5, y: 0, width: 117.5, height: 33 } }, { hidden: true, frame: { x: 0, y: 0, width: 0, height: 0 } }];
  const only = barOnMenuBar({ screen, height: 33, pill: 24, items, drawn: null, menus: null, content: 149 }).frame;
  assert.equal(only.x, 1549);
  const { frame, short } = barOnMenuBar({ screen, height: 33, pill: 24, items, drawn: { x: 1471.5, width: 1708 - 1471.5 }, menus: null, content: 149 });
  assert.deepEqual(frame, { x: 1472, y: 5, width: 1710 - 1472, height: 24 });
  assert.equal(short, false);
});

test("the bar reaches over Managr's own item, which it doesn't list", async () => {
  // Managr's item at 1300 is drawn; the band drops it, menuBarDrawn() counts it.
  const OWN = { id: "dev.irrg.managr|Managr|0", bundle: "dev.irrg.managr", title: "Managr", frame: { x: 1300, y: 0, width: 34, height: 33 } };
  const m = await bar({ fakes: { menuBarItems: fresh(A, B, OWN, CLOCK), menuBarDrawn: async () => ({ x: 1300, width: 400 }) } });
  await m.advance(1100);
  await m.advance(300);
  assert.equal(lastFrame(m).x, 1300);
  m.unmount();
});
