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
      publicIP: async () => ({ ip: "203.0.113.7", family: "IPv4", at: 1 }),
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
  const first = { interface: "en0", up: null, down: null };
  let calls = 0;
  const m = await wifi({
    shared: { "wifi.history": { at: 1_000_000 - 1500, history, rates: { up: 7, down: 9 } } },
    fakes: { networkRates: () => (calls++ === 0 ? first : { interface: "en0", up: 2000, down: 1_500_000 }) },
  });
  // Its first reading has no rates yet: it shows the shared history and
  // rates, without adding a sample of its own.
  assert.equal(m.called("networkRates").length, 1);
  assert.equal(m.view.history.length, 20);
  assert.equal(m.view.rates.down, 9);
  // Then it samples itself (its own reading in Managr), from that history.
  await m.advance(2000);
  assert.ok(m.view.history.length > 20);
  assert.equal(m.view.rates.down, 1_500_000);
  assert.equal(m.state.shared["wifi.history"].history.length, m.view.history.length);
  m.unmount();
});

test("a copy samples itself even while another shares fresh rates", async () => {
  const fresh = () => ({ at: Date.now(), history: [], rates: { up: 7, down: 9 } });
  const m = await wifi({ place: "rail", shared: { "wifi.history": fresh() } });
  m.state.shared["wifi.history"] = fresh();
  await m.advance(4000);
  assert.ok(m.called("networkRates").length >= 3);
  assert.equal(m.view.rates.down, 1_500_000);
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

test("the public IP is never asked for until Show is clicked", async () => {
  const m = await wifi();
  await m.advance(30_000);
  assert.equal(m.called("publicIP").length, 0);
  const row = m.render().find("public-ip");
  assert.ok(row.text().includes("Public IP") && row.text().includes("Show"));
  assert.ok(!m.render().text().includes("203.0.113.7"));
  await m.fire("public-ip-show", "click");
  assert.equal(m.called("publicIP").length, 1);
  assert.equal(m.cx.stopped, 1);
  assert.ok(m.render().find("public-ip").text().includes("203.0.113.7"));
  // Kept while the network stays: refreshes don't ask again.
  await m.advance(30_000);
  assert.equal(m.called("publicIP").length, 1);
  assert.ok(m.render().text().includes("203.0.113.7"));
  // Never saved or shared.
  assert.ok(!JSON.stringify(m.state.shared).includes("203.0.113.7"));
  assert.ok(!JSON.stringify(m.state.settings).includes("203.0.113.7"));
  m.unmount();
});

test("asking shows Asking…, and a second click meanwhile asks nothing", async () => {
  let answer;
  const m = await wifi({ fakes: { publicIP: () => new Promise((r) => (answer = r)) } });
  await m.fire("public-ip-show", "click");
  assert.ok(m.render().find("public-ip").text().includes("Asking…"));
  assert.equal(m.render().find("public-ip-show"), null);
  answer({ ip: "2001:db8::1", family: "IPv6", at: 1 });
  await m.settle();
  assert.ok(m.render().find("public-ip").text().includes("2001:db8::1"));
  assert.equal(m.called("publicIP").length, 1);
  m.unmount();
});

test("Copy and Hide beside the public IP", async () => {
  const m = await wifi();
  await m.fire("public-ip-show", "click");
  await m.fire("copy-public-ip", "click");
  assert.equal(m.cx.clipboard, "203.0.113.7");
  assert.equal(m.render().find("copy-public-ip").text(), "Copied");
  assert.equal(m.render().find("copy-ip").text(), "Copy");
  await m.fire("public-ip-hide", "click");
  assert.ok(!m.render().text().includes("203.0.113.7"));
  assert.ok(m.render().find("public-ip-show"));
  assert.equal(m.called("publicIP").length, 1);
  m.unmount();
});

test("a failed ask says so, and Try Again asks once more", async () => {
  let fails = true;
  const m = await wifi({ fakes: { publicIP: async () => (fails ? null : { ip: "203.0.113.7", family: "IPv4", at: 1 }) } });
  await m.fire("public-ip-show", "click");
  assert.ok(m.render().find("public-ip").text().includes("Couldn't reach Cloudflare."));
  fails = false;
  await m.fire("public-ip-retry", "click");
  assert.equal(m.called("publicIP").length, 2);
  assert.ok(m.render().find("public-ip").text().includes("203.0.113.7"));
  m.unmount();
});

test("a rejected ask is a failure too", async () => {
  const m = await wifi({ fakes: { publicIP: async () => { throw new Error("refused"); } } });
  await m.fire("public-ip-show", "click");
  assert.ok(m.render().find("public-ip-retry"));
  m.unmount();
});

test("the public IP clears when the network changes", async () => {
  let info = link;
  const m = await wifi({ fakes: { wifiInfo: async () => info } });
  await m.fire("public-ip-show", "click");
  assert.ok(m.render().text().includes("203.0.113.7"));
  info = { ...link, ip: "10.0.0.2", router: "10.0.0.1" };
  await m.advance(2000);
  assert.ok(!m.render().text().includes("203.0.113.7"));
  assert.ok(m.render().find("public-ip-show"));
  assert.equal(m.called("publicIP").length, 1);
  m.unmount();
});

test("the rail item never asks for the public IP", async () => {
  const m = await wifi({ place: "rail" });
  await m.advance(30_000);
  assert.equal(m.called("publicIP").length, 0);
  assert.equal(m.render().find("public-ip"), null);
  // Even if asked directly.
  m.view.askPublicIP(m.cx);
  await m.settle();
  assert.equal(m.called("publicIP").length, 0);
  m.unmount();
});
