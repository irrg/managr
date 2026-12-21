// The Wi-Fi mod: its pure logic (mods/wifi/wifi.js) and its view in the
// harness, as the Menu Bar band's icon and as its card.
import { test } from "node:test";
import assert from "node:assert/strict";
import { quality, barsIcon, rateText, details, pushed, spark, pollStep, title, HISTORY } from "../mods/wifi/wifi.js";
import { mount } from "./harness.js";

const LINK = { ssid: "Home", rssi: -54, noise: -92, channel: 36, band: "5", width: 80, txRate: 866.7, security: "WPA2 Personal", interface: "en0", ip: "192.168.1.20", router: "192.168.1.1" };

test("signal quality from RSSI", () => {
  assert.deepEqual(quality(-50), { bars: 3, word: "Good" });
  assert.deepEqual(quality(-60), { bars: 3, word: "Good" });
  assert.deepEqual(quality(-65), { bars: 2, word: "Fair" });
  assert.deepEqual(quality(-75), { bars: 1, word: "Weak" });
  assert.deepEqual(quality(-85), { bars: 0, word: "Weak" });
  assert.equal(quality(0), null);
  assert.equal(quality(null), null);
  assert.equal(quality(NaN), null);
});

test("bars icons", () => {
  assert.equal(barsIcon(null), "wifi-off");
  assert.equal(barsIcon({ rssi: -50 }), "wifi");
  assert.equal(barsIcon({ rssi: -65 }), "wifi-high");
  assert.equal(barsIcon({ rssi: -75 }), "wifi-low");
  assert.equal(barsIcon({ rssi: -90 }), "wifi-zero");
  assert.equal(barsIcon({ rssi: 0 }), "wifi-zero");
});

test("rates read as words", () => {
  assert.equal(rateText(0), "0 B/s");
  assert.equal(rateText(12), "12 B/s");
  assert.equal(rateText(999), "999 B/s");
  assert.equal(rateText(1000), "1.0 KB/s");
  assert.equal(rateText(1234), "1.2 KB/s");
  assert.equal(rateText(340_000), "340 KB/s");
  assert.equal(rateText(1_250_000), "1.3 MB/s");
  assert.equal(rateText(12_000_000_000), "12 GB/s");
  assert.equal(rateText(1_250_000, true), "1.3M");
  assert.equal(rateText(340_000, true), "340K");
  assert.equal(rateText(5, true), "5B");
  assert.equal(rateText(null), "—");
  assert.equal(rateText(-1), "—");
  assert.equal(rateText(undefined, true), "—");
});

test("the card's details", () => {
  const d = Object.fromEntries(details(LINK));
  assert.equal(d.Signal, "-54 dBm · Good");
  assert.equal(d.Noise, "-92 dBm");
  assert.equal(d.Channel, "36 (5 GHz, 80 MHz)");
  assert.equal(d["Link speed"], "867 Mbps");
  assert.equal(d["IP address"], "192.168.1.20");
  assert.equal(d.Router, "192.168.1.1");
  // Missing facts leave their lines out.
  const bare = Object.fromEntries(details({ rssi: -70, channel: 6 }));
  assert.deepEqual(Object.keys(bare), ["Signal", "Channel"]);
  assert.equal(bare.Channel, "6");
  assert.deepEqual(details(null), []);
  assert.equal(title(LINK), "Home");
  assert.equal(title({ ...LINK, ssid: null }), "Wi-Fi");
  assert.equal(title(null), "Wi-Fi");
});

test("history keeps the last readings", () => {
  let h = [];
  for (let i = 0; i < 40; i++) h = pushed(h, i);
  assert.equal(h.length, HISTORY);
  assert.equal(h[0], 10);
  assert.equal(h.at(-1), 39);
  assert.deepEqual(pushed([1], undefined), [1, null]);
  assert.deepEqual(pushed([1, 2, 3], 4, 2), [3, 4]);
});

test("sparkline bars", () => {
  assert.deepEqual(spark([0, 50, 100], 10, null, 4), [0, 0, 5, 10]);
  // A tiny reading still shows; none shows nothing.
  assert.deepEqual(spark([1, null, 1000], 10, null, 3), [1, 0, 10]);
  // A shared scale, and readings above it capped.
  assert.deepEqual(spark([50, 300], 10, 100, 2), [5, 10]);
  assert.deepEqual(spark([], 10, null, 3), [0, 0, 0]);
  assert.equal(spark(Array(50).fill(1), 10).length, HISTORY);
});

test("polls only while drawn", () => {
  assert.equal(pollStep(1000, 900, 1500), "poll");
  // Asked to redraw and not drawn since: not showing.
  assert.equal(pollStep(1000, 1200, 1500), "skip");
  assert.equal(pollStep(1000, 1200, 99_000), "skip");
  // Not drawn for a while: ask once.
  assert.equal(pollStep(1000, 900, 4000), "probe");
  assert.equal(pollStep(0, 0, 0), "poll");
});

const icon = (opts = {}) =>
  mount("wifi", {
    props: { place: "menubar", size: 16, width: 40, height: 40, side: "left", wide: false, ...opts.props },
    fakes: { wifiInfo: async () => ({ ...LINK }), networkRates: () => ({ interface: "en0", up: 2000, down: 1_500_000 }), ...opts.fakes },
  });

test("the icon draws bars and reads every two seconds, without rates when narrow", async () => {
  const m = await icon();
  const el = m.render();
  assert.ok(el.find("wifi-icon"));
  assert.equal(m.called("wifiInfo").length, 1);
  assert.equal(m.called("networkRates").length, 0);
  await m.advance(2000);
  assert.equal(m.called("wifiInfo").length, 2);
  // Drawing reads nothing.
  m.render();
  assert.equal(m.called("wifiInfo").length, 2);
  m.unmount();
});

test("the wide icon shows the rates", async () => {
  const m = await icon({ props: { wide: true, width: 72, height: 28 } });
  const text = m.render().text();
  assert.match(text, /↑2\.0K/);
  assert.match(text, /↓1\.5M/);
  m.unmount();
});

test("an icon that isn't drawn stops reading", async () => {
  let n = 0;
  const m = await icon({ fakes: { wifiInfo: async () => ({ ...LINK, rssi: -50 - (n++ % 20) }) } });
  // Never drawn after its first read asked to redraw: it skips.
  await m.advance(10_000);
  assert.equal(m.called("wifiInfo").length, 1);
  // Drawn again: it reads again.
  m.render();
  await m.advance(2000);
  assert.equal(m.called("wifiInfo").length, 2);
  m.unmount();
});

test("an unchanged icon still drawn keeps reading (probing)", async () => {
  const m = await icon();
  m.render();
  for (let i = 0; i < 5; i++) {
    await m.advance(2000);
    m.render();
  }
  assert.ok(m.called("wifiInfo").length >= 4, String(m.called("wifiInfo").length));
  m.unmount();
});

const card = (opts = {}) =>
  mount("wifi", {
    props: { place: "popover", size: "card", width: 276, height: 0, item: { id: "com.apple.menuextra.wifi|wifi|0" } },
    fakes: { wifiInfo: async () => ({ ...LINK }), networkRates: () => ({ interface: "en0", up: 2000, down: 1_500_000 }), ...opts.fakes },
  });

test("the card shows the link and live rates, read each second", async () => {
  const m = await card();
  const el = m.render();
  const text = el.text();
  assert.match(text, /Home/);
  assert.match(text, /-54 dBm · Good/);
  assert.match(text, /36 \(5 GHz, 80 MHz\)/);
  assert.match(text, /867 Mbps/);
  assert.match(text, /192\.168\.1\.1/);
  assert.match(text, /1\.5 MB\/s/);
  assert.match(text, /2\.0 KB\/s/);
  assert.ok(el.find("bar-29"), "a sparkline of 30 bars");
  await m.advance(1000);
  assert.equal(m.called("wifiInfo").length, 2);
  assert.equal(m.called("networkRates").length, 2);
  m.unmount();
});

test("the card without a name or a link", async () => {
  const unnamed = await card({ fakes: { wifiInfo: async () => ({ ...LINK, ssid: null }) } });
  assert.match(unnamed.render().text(), /Location/);
  unnamed.unmount();
  const off = await card({ fakes: { wifiInfo: async () => null, networkRates: () => null } });
  const text = off.render().text();
  assert.match(text, /not joined/);
  off.unmount();
  const refused = await card({ fakes: { wifiInfo: async () => Promise.reject(new Error("wifi didn't declare \"network\"")) } });
  assert.match(refused.render().text(), /network/);
  refused.unmount();
});

test("an error clears once a read works", async () => {
  let fail = true;
  const m = await card({ fakes: { wifiInfo: async () => (fail ? Promise.reject(new Error("boom")) : null) } });
  assert.match(m.render().text(), /boom/);
  fail = false;
  await m.advance(1000);
  assert.doesNotMatch(m.render().text(), /boom/);
  assert.match(m.render().text(), /not joined/);
  m.unmount();
});
