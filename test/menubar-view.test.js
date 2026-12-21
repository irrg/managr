// The Menu Bar mod's view, in the harness: the band in the rail and its card.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";

const A = { id: "com.a|x|0", bundle: "com.a", title: "Alpha" };
const B = { id: "com.b|y|0", bundle: "com.b", title: "Beta" };
// Each read returns new objects, as the host does.
const fresh = (...list) => async () => list.map((i) => ({ ...i }));

const band = (opts = {}) =>
  mount("menubar", {
    props: { place: "rail", frame: { x: 0, y: 100 }, side: "left", width: 40 },
    settings: { menubar: { place: "rail", keep: ["com.a|x"] }, rail: {} },
    ...opts,
    fakes: { menuBarItems: fresh(A, B), itemMenu: async () => [{ title: "Open", enabled: true, checked: false, index: 0 }], ...opts.fakes },
  });

const bounds = { x: 4, y: 200, width: 40, height: 40 };

test("the band shows kept items, then More", async () => {
  const m = await band();
  const ids = m.render().ids();
  assert.ok(ids.includes("band-com.a|x"));
  assert.ok(ids.includes("band-more"));
  assert.ok(!ids.includes("band-com.b|y"));
  assert.equal(m.state.shared["band:menubar"], true);
  // The band hands its read to cards.
  assert.deepEqual(m.state.shared["menubar-items"].items.map((i) => i.id), [A.id, B.id]);
  m.unmount();
});

test("More opens the card, and the card lists only the rest", async () => {
  const m = await band();
  await m.fire("band-more", "mouse_move", { bounds });
  await m.fire("band-more", "click");
  const [[name, opts]] = m.called("openSurface");
  assert.equal(name, "popover");
  assert.equal(opts.props.item, "menubar");
  assert.equal(m.state.shared["menubar-pick"].key, "more");
  assert.equal(m.state.shared.lit, "menubar");
  m.unmount();

  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: { keep: ["com.a|x"] } },
    shared: m.state.shared,
    now: m.clock.now,
    fakes: { menuBarItems: fresh(A, B) },
  });
  const ids = card.render().ids();
  assert.ok(ids.includes(`item-${B.id}`));
  assert.ok(!ids.includes(`item-${A.id}`));
  card.unmount();
});

test("the way to the card lets the pointer pass (left side)", async () => {
  const m = await band();
  await m.fire("band-more", "mouse_move", { bounds });
  await m.fire("band-more", "click");
  const aim = m.state.shared.aim;
  assert.equal(aim.mod, "popover");
  // Straight off the rail, as tall as the icon.
  assert.equal(aim.path.x, 4);
  assert.equal(aim.path.y, 300);
  assert.equal(aim.path.height, 40);
  assert.ok(aim.path.width > 1000);
  m.unmount();
});

test("the way to the card on the bottom runs up", async () => {
  const m = await band({ props: { place: "rail", frame: { x: 0, y: 100 }, side: "bottom", width: 40 } });
  await m.fire("band-more", "mouse_move", { bounds });
  await m.fire("band-more", "click");
  const r = m.state.shared.aim.path;
  assert.equal(r.x, 4);
  assert.equal(r.width, 40);
  assert.equal(r.y + r.height, 340);
  m.unmount();
});

test("resting on an icon shows its tag", async () => {
  const m = await band();
  await m.fire("band-com.a|x", "mouse_move", { bounds });
  await m.advance(149);
  assert.equal(m.called("openSurface").length, 0);
  await m.advance(1);
  const [[name, opts]] = m.called("openSurface");
  assert.equal(name, "tag");
  assert.equal(opts.key, "popover");
  assert.equal(opts.props.title, "Alpha");
  m.unmount();
});

test("a hover tag doesn't replace an open card", async () => {
  const m = await band({ fakes: { openSurfaceKey: (k) => (k === "popover" ? "popover" : null) } });
  await m.fire("band-com.a|x", "mouse_move", { bounds });
  await m.advance(500);
  assert.equal(m.called("openSurface").length, 0);
  m.unmount();
});

test("leaving an icon before the tag shows cancels it", async () => {
  const m = await band();
  await m.fire("band-com.a|x", "mouse_move", { bounds });
  await m.fire("band-com.a|x", "hover", false);
  await m.advance(500);
  assert.equal(m.called("openSurface").length, 0);
  m.unmount();
});

test("a kept icon with a menu opens its card; without one it's pressed", async () => {
  const m = await band();
  await m.fire("band-com.a|x", "mouse_move", { bounds });
  await m.fire("band-com.a|x", "click");
  assert.equal(m.called("openSurface")[0][0], "popover");
  assert.equal(m.state.shared["menubar-pick"].item.id, A.id);
  m.unmount();

  const n = await band({ fakes: { itemMenu: async () => null, pressItem: async () => true } });
  await n.fire("band-com.a|x", "mouse_move", { bounds });
  await n.fire("band-com.a|x", "click");
  assert.equal(n.called("openSurface").length, 0);
  assert.deepEqual(n.called("pressItem"), [[A.id]]);
  n.unmount();
});

test("an item missing from one read is held, and its seen time stays fresh", async () => {
  let reads = 0;
  // A shows on every read but the last few.
  const m = await band({ fakes: { menuBarItems: async () => (++reads < 40 ? [{ ...A }, { ...B }] : [{ ...B }]) } });
  await m.advance(2000 * 45);
  assert.ok(reads >= 40);
  assert.ok(m.render().ids().includes("band-com.a|x"), "held after it went");
  await m.advance(61_000);
  assert.ok(!m.render().ids().includes("band-com.a|x"), "dropped after the hold");
  m.unmount();
});

test("the band doesn't read while the rail is hidden", async () => {
  let reads = 0;
  const m = await band({ settings: { menubar: { place: "rail", keep: [] }, rail: { hidden: true } }, fakes: { menuBarItems: async () => (reads++, []) } });
  await m.advance(10_000);
  assert.equal(reads, 0);
  m.unmount();
});

// The card opened from a kept icon's right-click: keep or move it.
async function managed() {
  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: { keep: ["com.a|x"] } },
    shared: { "menubar-pick": { item: { ...A }, manage: true, key: "com.a|x", at: 1_000_000 } },
    fakes: { menuBarItems: fresh(A, B), itemMenu: async () => null },
  });
  return card;
}

test("the card can unpin an item after a refresh brings new objects", async () => {
  const card = await managed();
  assert.ok(card.render().find(/Move to More/));
  // Refreshes replace the items with new objects.
  await card.advance(5000);
  assert.ok(card.called("menuBarItems").length >= 2);
  assert.ok(card.render().find(/Move to More/));
  await card.fire("keep", "click");
  assert.deepEqual(card.state.settings.menubar.keep, []);
  assert.ok(card.render().find(/Keep in the Bar/));
  await card.fire("keep", "click");
  assert.deepEqual(card.state.settings.menubar.keep, ["com.a|x"]);
  card.unmount();
});

test("a row's pin and right-click keep or move it", async () => {
  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: { keep: [] } },
    fakes: { menuBarItems: fresh(A, B) },
  });
  await card.fire(`pin-${B.id}`, "click");
  assert.deepEqual(card.state.settings.menubar.keep, ["com.b|y"]);
  await card.fire(`item-${B.id}`, "mouse_down:right");
  assert.deepEqual(card.state.settings.menubar.keep, []);
  card.unmount();
});

test("an entry runs, and the card closes; a failure says so", async () => {
  const menu = [{ title: "Do it", enabled: true, checked: false, index: 0 }];
  let ok = true;
  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: {} },
    fakes: { menuBarItems: fresh(A), itemMenu: async () => menu, runMenuEntry: async () => ok },
  });
  await card.fire(`item-${A.id}`, "click");
  await card.fire("entry-0", "click");
  assert.deepEqual(card.called("runMenuEntry"), [[A.id, [0]]]);
  assert.equal(card.called("closeWindow").length, 1);
  ok = false;
  await card.fire("entry-0", "click");
  assert.ok(card.render().find(/Couldn't run that/));
  card.unmount();
});

test("without Accessibility the card points to Settings", async () => {
  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: {} },
    fakes: {
      menuBarItems: async () => {
        throw new Error("Allow it in Privacy & Security");
      },
    },
  });
  await card.fire("open-settings", "click");
  assert.equal(card.called("openAccessibilitySettings").length, 1);
  card.unmount();
});

test("hiding without the menu bar's file: the band warns, the card says how", async () => {
  const error = "Allow the menu bar's settings file in Managr Preferences › Permissions, to hide menu bar items";
  const m = await band({ fakes: { menuBarHiding: () => ({ hidden: [], error }) } });
  assert.ok(m.render().ids().includes("band-access"));
  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: { keep: [] } },
    shared: m.state.shared,
    now: m.clock.now,
    fakes: { menuBarItems: fresh(A, B), menuBarHiding: () => ({ hidden: [], error }) },
  });
  await card.fire("open-permissions", "click");
  assert.equal(card.called("openPreferences").length, 1);
  card.unmount();
  m.unmount();
});

// A describer's answer, as describeItems() gives it, one per item.
const OneDrive = { id: "com.microsoft.OneDrive-mac|od|0", bundle: "com.microsoft.OneDrive-mac", app: "OneDrive", title: "OneDrive\nBacked up and synced" };
const describing = (answer) => ({
  menuBarItems: fresh(A, OneDrive),
  describeItems: (items) => items.map((i) => (i.bundle === OneDrive.bundle ? answer : null)),
});

test("a describer's words show in the band's wide row, its tag and the card", async () => {
  const m = await band({
    props: { place: "rail", frame: { x: 0, y: 100 }, side: "left", width: 40, wide: true, room: 200 },
    settings: { menubar: { place: "rail", keep: ["com.microsoft.OneDrive-mac|od"] }, rail: {} },
    fakes: describing({ name: "OneDrive", state: "Synced" }),
  });
  // Asked with who each item is and its title.
  const [[asked]] = m.called("describeItems");
  assert.deepEqual(asked[1], { id: OneDrive.id, bundle: OneDrive.bundle, app: "OneDrive", ident: "od", title: OneDrive.title });
  const text = m.render().text();
  assert.match(text, /OneDriveSynced/);
  assert.doesNotMatch(text, /Backed up/);
  await m.fire("band-com.microsoft.OneDrive-mac|od", "mouse_move", { bounds });
  await m.advance(150);
  const [[, opts]] = m.called("openSurface");
  assert.equal(opts.props.title, "OneDrive");
  assert.equal(opts.props.hint, "Synced");
  m.unmount();

  const card = await mount("menubar", { props: { place: "popover" }, settings: { menubar: { keep: [] } }, fakes: describing({ name: "OneDrive", state: "Paused", icon: "pause" }) });
  const row = card.render().find(`item-${OneDrive.id}`);
  assert.match(row.text(), /OneDrivePaused/);
  card.unmount();
});

test("without describers (or when asking fails) titles show as before", async () => {
  const m = await band({
    settings: { menubar: { place: "rail", keep: ["com.microsoft.OneDrive-mac|od"] }, rail: {} },
    fakes: { menuBarItems: fresh(A, OneDrive), describeItems: () => { throw new Error("no"); } },
  });
  await m.fire("band-com.microsoft.OneDrive-mac|od", "mouse_move", { bounds });
  await m.advance(150);
  const [[, opts]] = m.called("openSurface");
  assert.equal(opts.props.hint, "Backed up and synced");
  m.unmount();
});

// Routes: Wi-Fi's icon and card are the wifi mod's.
const W = { id: "com.apple.menuextra.wifi|wifi|0", bundle: "com.apple.menuextra.wifi", title: "Wi-Fi, connected, 3 bars" };
const wifiRoute = (names, place) => (names.includes("com.apple.menuextra.wifi") && (place === "menuBarIcon" || place === "menuBarCard") ? "wifi" : null);

test("a routed item's face is its icon mod, with its props", async () => {
  const m = await band({ settings: { menubar: { place: "rail", keep: ["com.apple.menuextra.wifi", "com.a|x"] }, rail: {} }, fakes: { menuBarItems: fresh(W, A), route: wifiRoute } });
  const el = m.render();
  const mods = [...el.walk()].filter((e) => e.kind === "mod");
  assert.equal(mods.length, 1);
  assert.equal(mods[0].mod, "wifi");
  assert.equal(mods[0].props.place, "menubar");
  assert.equal(mods[0].props.item.bundle, "com.apple.menuextra.wifi");
  assert.equal(mods[0].props.wide, false);
  assert.ok(el.find("band-com.a|x"));
  // Routes are asked when reading, not while drawing.
  const asked = m.called("route").length;
  m.render();
  assert.equal(m.called("route").length, asked);
  // Clicking it opens the card without reading its menu.
  await m.fire("band-com.apple.menuextra.wifi|wifi", "mouse_move", { bounds });
  await m.fire("band-com.apple.menuextra.wifi|wifi", "click");
  assert.equal(m.called("itemMenu").length, 0);
  assert.equal(m.called("openSurface").at(-1)[0], "popover");
  m.unmount();
});

test("a routed card shows its mod, then the real menu on request", async () => {
  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: { keep: [] } },
    shared: { "menubar-pick": { item: W, key: "com.apple.menuextra.wifi", at: 1_000_000 } },
    fakes: { menuBarItems: fresh(W), route: wifiRoute, itemMenu: async () => null, pressItem: async () => true },
  });
  let el = card.render();
  const mod = [...el.walk()].find((e) => e.kind === "mod");
  assert.equal(mod.mod, "wifi");
  assert.equal(mod.props.place, "popover");
  assert.match(el.text(), /Open Wi-Fi menu…/);
  // No menu: pressed, and the card closes.
  await card.fire("open-menu", "click");
  assert.equal(card.called("pressItem").length, 1);
  assert.equal(card.called("closeWindow").length, 1);
  card.unmount();
});

test("a right-click on a routed item manages it, without its card mod", async () => {
  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: { keep: [] } },
    shared: { "menubar-pick": { item: W, key: "com.apple.menuextra.wifi", manage: true, at: 1_000_000 } },
    fakes: { menuBarItems: fresh(W), route: wifiRoute, itemMenu: async () => null },
  });
  const el = card.render();
  assert.ok(![...el.walk()].some((e) => e.kind === "mod"));
  assert.ok(el.find("keep"));
  card.unmount();
});

test("Open … menu… shows the item's own menu when it has one", async () => {
  const card = await mount("menubar", {
    props: { place: "popover" },
    settings: { menubar: { keep: [] } },
    shared: { "menubar-pick": { item: W, key: "com.apple.menuextra.wifi", at: 1_000_000 } },
    fakes: { menuBarItems: fresh(W), route: wifiRoute, itemMenu: async () => [{ title: "Turn Wi-Fi Off", enabled: true, checked: false, index: 0 }] },
  });
  await card.fire("open-menu", "click");
  const el = card.render();
  assert.ok(![...el.walk()].some((e) => e.kind === "mod"));
  assert.match(el.text(), /Turn Wi-Fi Off/);
  card.unmount();
});

test("the wide rail gives a routed icon room beside it", async () => {
  const m = await band({
    props: { place: "rail", frame: { x: 0, y: 100 }, side: "left", width: 40, wide: true, room: 200 },
    settings: { menubar: { place: "rail", keep: ["com.apple.menuextra.wifi"] }, rail: {} },
    fakes: { menuBarItems: fresh(W), route: wifiRoute },
  });
  const mod = [...m.render().walk()].find((e) => e.kind === "mod");
  assert.equal(mod.props.wide, true);
  assert.equal(mod.props.width, 28 + 44);
  assert.equal(mod.props.height, 28);
  m.unmount();
});

test("changed routes reach the band on its next read", async () => {
  let on = false;
  const m = await band({
    settings: { menubar: { place: "rail", keep: ["com.apple.menuextra.wifi"] }, rail: {} },
    fakes: { menuBarItems: fresh(W), route: (names, place) => (on ? wifiRoute(names, place) : null) },
  });
  assert.ok(![...m.render().walk()].some((e) => e.kind === "mod"));
  on = true;
  await m.advance(2500);
  assert.ok([...m.render().walk()].some((e) => e.kind === "mod" && e.mod === "wifi"));
  m.unmount();
});
