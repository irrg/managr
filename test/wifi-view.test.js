// The Wi-Fi mod's views in the harness: its card (popover and tile) with
// data, with Wi-Fi off and without Location, the rate history, Copy, and
// the rail item's icon.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";

const link = {
  ssid: "Home",
  rssi: -58,
  noise: -92,
  channel: 149,
  band: "5",
  width: 80,
  txRate: 866.7,
  security: "WPA3 Personal",
  interface: "en0",
  ip: "192.168.1.23",
  router: "192.168.1.1",
};

const wifi = ({ info = link, name = null, rates = { interface: "en0", up: 2000, down: 1_500_000 }, place = "popover", ...opts } = {}) =>
  mount("wifi", {
    props: { place, width: 40, height: 40 },
    settings: { wifi: { refresh: 2 } },
    ...opts,
    fakes: {
      wifiInfo: async () => info,
      wifiName: async () => name,
      networkRates: () => rates,
      hasIcon: () => true,
      ...opts.fakes,
    },
  });

test("the card shows the link's details and rates", async () => {
  const m = await wifi();
  const text = m.render().text();
  for (const part of ["Home", "-58 dBm · Good", "-92 dBm", "149 · 5 GHz · 80 MHz", "867 Mbps", "WPA3 Personal", "192.168.1.23", "192.168.1.1", "1.5 MB/s", "2.0 KB/s", "Last 60 seconds"]) {
    assert.ok(text.includes(part), `${part} in ${text}`);
  }
  // The name came with wifiInfo(): no need to ask for it.
  assert.equal(m.called("wifiName").length, 0);
  m.unmount();
});

test("the history is one bar per sample across the minute, filling from the right", async () => {
  const m = await wifi();
  const bars = m.render().find("spark-down").kids;
  assert.equal(bars.length, 30);
  assert.equal(m.view.history.length, 1);
  await m.advance(10_000);
  assert.equal(m.view.history.length, 6);
  assert.equal(m.called("networkRates").length, 6);
  await m.advance(120_000);
  assert.equal(m.view.history.length, 30);
  assert.equal(m.render().find("spark-down").kids.length, 30);
  m.unmount();
});

test("a slower refresh means fewer, wider bars", async () => {
  const m = await wifi({ settings: { wifi: { refresh: 5 } } });
  assert.equal(m.render().find("spark-up").kids.length, 12);
  m.unmount();
});

test("a card opening later picks up the rail item's history", async () => {
  const history = Array.from({ length: 20 }, (_, i) => ({ at: 1_000_000 - (20 - i) * 2000, up: 1, down: 1 }));
  const m = await wifi({ shared: { "wifi.history": { at: 1_000_000 - 1500, by: -1, history, rates: { up: 1, down: 1 } } } });
  // It follows the copy that's sampling, without a sample of its own.
  assert.equal(m.view.history.length, 20);
  assert.equal(m.called("networkRates").length, 0);
  // Once that copy stops, it samples itself, from that history.
  await m.advance(4000);
  assert.ok(m.called("networkRates").length >= 1);
  assert.ok(m.view.history.length > 20);
  assert.equal(m.state.shared["wifi.history"].by, m.view.me);
  m.unmount();
});

test("a shared value dated in the future is ignored", async () => {
  const bad = { at: 9_999_999_999, by: -1, history: [{ at: 9_999_999_999, up: 1e12, down: 1e12 }], rates: null };
  const m = await wifi({ shared: { "wifi.history": bad } });
  assert.equal(m.called("networkRates").length, 1);
  assert.equal(m.view.history.length, 1);
  assert.equal(m.view.history[0].down, 1_500_000);
  m.unmount();
});

test("the rail item never asks for the network's name", async () => {
  const m = await wifi({ place: "rail", info: { ...link, ssid: null } });
  await m.advance(10_000);
  assert.equal(m.called("wifiName").length, 0);
  m.unmount();
});

test("without a name the card asks once per network, and again after 30 s", async () => {
  const m = await wifi({ info: { ...link, ssid: null }, name: null });
  await m.advance(10_000);
  assert.equal(m.called("wifiName").length, 1);
  await m.advance(22_000);
  assert.equal(m.called("wifiName").length, 2);
  m.unmount();
});

test("Copy puts the local IP on the clipboard", async () => {
  const m = await wifi();
  await m.fire("copy-ip", "click");
  assert.equal(m.cx.clipboard, "192.168.1.23");
  assert.equal(m.cx.stopped, 1);
  assert.equal(m.render().find("copy-ip").text(), "Copied");
  await m.advance(1500);
  assert.equal(m.render().find("copy-ip").text(), "Copy");
  m.unmount();
});

test("no Copy without a local IP", async () => {
  const m = await wifi({ info: { ...link, ip: null } });
  assert.equal(m.render().find("copy-ip"), null);
  assert.ok(m.render().text().includes("None"));
  m.unmount();
});

test("with Wi-Fi off the card says so", async () => {
  const m = await wifi({ info: null });
  const text = m.render().text();
  assert.equal(text, "Wi-Fi is off or not joined to a network.");
  m.unmount();
});

test("without Location the card asks for it in place of the name", async () => {
  const m = await wifi({ info: { ...link, ssid: null }, name: null });
  const text = m.render().text();
  assert.match(text, /Allow Location for Managr/);
  assert.ok(text.includes("-58 dBm"));
  assert.equal(m.called("wifiName").length, 1);
  m.unmount();
});

test("in a tile the name comes from wifiName()", async () => {
  const m = await wifi({ place: "tile", info: { ...link, ssid: null }, name: "Office" });
  assert.ok(m.render().text().startsWith("Office"));
  m.unmount();
});

test("the rail item's bars follow the signal", async () => {
  for (const [rssi, glyph] of [[-50, "wifi"], [-60, "wifi-high"], [-70, "wifi-low"], [-85, "wifi-zero"]]) {
    const m = await wifi({ place: "rail", info: { ...link, rssi } });
    assert.equal(m.render().findAll((e) => e.kind === "svg")[0].path, `icons/${glyph}.svg`);
    m.unmount();
  }
});

test("the rail item shows Wi-Fi off, and a fallback for a missing icon", async () => {
  const off = await wifi({ place: "rail", info: null });
  assert.equal(off.render().findAll((e) => e.kind === "svg")[0].path, "icons/wifi-off.svg");
  off.unmount();
  const missing = await wifi({ place: "rail", fakes: { hasIcon: () => false } });
  assert.equal(missing.render().findAll((e) => e.kind === "svg")[0].path, "icons/wifi.svg");
  missing.unmount();
});

test("a failed read shows Wi-Fi as off", async () => {
  const m = await wifi({ fakes: { wifiInfo: async () => { throw new Error("nope"); }, networkRates: () => { throw new Error("nope"); } } });
  assert.equal(m.render().text(), "Wi-Fi is off or not joined to a network.");
  assert.equal(m.view.history.length, 0);
  m.unmount();
});
