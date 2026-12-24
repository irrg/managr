// Open as Window (MAN-38): a launchable rail item's card pops out into its
// tile. The popover asks for the button (props().popOut) only for an item
// whose mod is launchable, on and not opted out; managr/ui's card() draws
// it in the mod's own title row; the item's right-click menu offers it too.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";

const screen = { main: true, visible: { x: 0, y: 0, width: 1440, height: 900 } };
const WIFI = [{ name: "wifi", title: "Wi-Fi", popOut: true }];
const OPTED_OUT = [{ name: "wifi", title: "Wi-Fi", popOut: false }];

// The popover's embedded item mod.
const contentOf = (root) => root.findAll((e) => e.kind === "mod" && e.key === "content")[0];

const itemCard = (item, list) =>
  mount("popover", {
    props: { item, at: { x: 60, y: 690, width: 276, height: 60 }, anchor: { x: 6, y: 700, width: 40, height: 40 }, fit: "center", width: 276, height: 60 },
    settings: { window: {}, windows: {}, popover: {} },
    shared: { lit: item },
    fakes: { screens: () => [screen], pointer: () => ({ x: 20, y: 720 }), surface: () => null, tiles: () => list, theme: () => defaultTheme() },
  });

test("the popover asks for Open as Window only for a launchable item that doesn't opt out", async () => {
  const on = await itemCard("wifi", WIFI);
  assert.equal(contentOf(on.render()).props.popOut, "wifi");
  on.unmount();
  // Not launchable (or switched off: tiles() leaves it out).
  const trash = await itemCard("trash", WIFI);
  assert.equal(contentOf(trash.render()).props.popOut, undefined);
  trash.unmount();
  // "popOut": false in its mod.json.
  const out = await itemCard("wifi", OPTED_OUT);
  assert.equal(contentOf(out.render()).props.popOut, undefined);
  out.unmount();
});

test("an app's card never gets it, even when its mod is launchable", async () => {
  const m = await mount("popover", {
    props: { bundle: "com.apple.Music", name: "Music", at: { x: 60, y: 690, width: 276, height: 60 }, anchor: { x: 6, y: 700, width: 40, height: 40 }, fit: "center", width: 276, height: 60 },
    settings: { window: {}, windows: {}, popover: {} },
    fakes: { screens: () => [screen], pointer: () => ({ x: 20, y: 720 }), surface: () => null, route: () => "music", windows: () => [], tiles: () => [{ name: "music", title: "Music", popOut: true }], theme: () => defaultTheme() },
  });
  assert.equal(contentOf(m.render()).props.popOut, undefined);
  m.unmount();
});

const link = { ssid: "Home", rssi: -58, noise: -92, channel: 149, band: "5", width: 80, txRate: 866.7, security: "WPA3 Personal", interface: "en0", ip: "192.168.1.23", router: "192.168.1.1" };
const wifi = (props) =>
  mount("wifi", {
    props: { place: "popover", width: 252, height: 0, ...props },
    settings: { wifi: { refresh: 2 } },
    shared: { lit: "wifi" },
    fakes: { wifiInfo: async () => link, wifiName: async () => null, networkRates: () => ({ interface: "en0", up: 1, down: 2 }), hasIcon: () => true, theme: () => defaultTheme() },
  });

test("card() draws the button in the mod's own title row; a click opens the tile and closes the card", async () => {
  const m = await wifi({ popOut: "wifi" });
  const root = m.render();
  const button = root.find("pop-out");
  assert.ok(button, "the button is drawn");
  assert.ok(button.findAll((e) => e.kind === "svg").some((e) => e.path === "icons/picture-in-picture-2.svg"));
  // In the title row: the same row as the card's title.
  const head = root.findAll((e) => e.find?.("pop-out") && !e.text().includes("Signal"));
  assert.ok(head.some((e) => e.text().includes("Home")), "beside the title, not among the sections");
  await m.fire("pop-out", "click");
  assert.deepEqual(m.called("openTile"), [["wifi"]]);
  assert.equal(m.called("closeWindow").length, 1);
  assert.equal(m.state.shared.lit, null);
  m.unmount();
});

test("without popOut (the tile, or an opted-out card), no button", async () => {
  for (const props of [{}, { place: "tile", width: 468, height: 0 }]) {
    const m = await wifi(props);
    assert.ok(!m.render().ids().includes("pop-out"));
    m.unmount();
  }
});

// The rail's item menu.
const rail = (list) =>
  mount("rail", {
    settings: { rail: { sections: [{ apps: [], running: true }, { items: ["wifi", "trash"] }] }, windows: {} },
    fakes: { screens: () => [screen], tiles: () => list },
  });
const menuOf = (m) => m.called("openSurface").filter(([n]) => n === "app-menu")[0]?.[1];

test("right-click on a launchable item: its menu offers Open as Window; other items and opted-out ones don't", async () => {
  const m = await rail(WIFI);
  await m.fire("card-wifi", "mouse_down:right");
  assert.equal(menuOf(m).props.section.open, "wifi");
  m.unmount();
  const t = await rail(WIFI);
  await t.fire("card-trash", "mouse_down:right");
  assert.equal(menuOf(t).props.section.open, null);
  t.unmount();
  const o = await rail(OPTED_OUT);
  await o.fire("card-wifi", "mouse_down:right");
  assert.equal(menuOf(o).props.section.open, null);
  o.unmount();
});

test("the menu's Open as Window comes first and opens the tile", async () => {
  const add = { block: "rail", key: "sections", value: [{ apps: [] }] };
  const m = await mount("app-menu", { props: { section: { add, remove: null, open: "wifi" }, width: 220 }, fakes: { windows: () => [], route: () => null, screens: () => [] } });
  const rows = m.render().findAll((e) => ["open-window", "add-section", "remove-section"].includes(e.idOf)).map((e) => e.text());
  assert.deepEqual(rows, ["Open as Window", "Add Section"]);
  await m.fire("open-window", "click");
  assert.deepEqual(m.called("openTile"), [["wifi"]]);
  assert.equal(m.called("setSetting").length, 0);
  assert.equal(m.called("closeWindow").length, 1);
  m.unmount();
  // Without `open`, it isn't there.
  const a = await mount("app-menu", { props: { section: { add, remove: null }, width: 220 }, fakes: { windows: () => [], route: () => null, screens: () => [] } });
  assert.ok(!a.render().ids().includes("open-window"));
  a.unmount();
});
