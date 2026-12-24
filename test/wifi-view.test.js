// The Wi-Fi mod's views in the harness: its card (popover and tile) with
// data, with Wi-Fi off and without Location, the rate history, Copy, and
// the rail item's icon.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";

const t = defaultTheme();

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

// The icons drawn below an element.
const glyphs = (el) => el.findAll((e) => e.kind === "svg").map((e) => e.path);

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
  for (const part of ["Home", "Good signal", "−58 dBm", "−92 dBm", "149 · 5 GHz · 80 MHz", "867 Mbps", "WPA3 Personal", "192.168.1.23", "192.168.1.1", "1.5 MB/s", "2.0 KB/s", "Last 60 seconds"]) {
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
  assert.ok(m.cx.stopped >= 1, "the click stays with the button");
  assert.ok(glyphs(m.render().find("copy-ip")).includes("icons/check.svg"), "the check, for a moment");
  await m.advance(1500);
  assert.ok(glyphs(m.render().find("copy-ip")).includes("icons/copy.svg"));
  m.unmount();
});

test("no Copy without a local IP", async () => {
  const m = await wifi({ info: { ...link, ip: null } });
  assert.equal(m.render().find("copy-ip"), null);
  assert.ok(m.render().text().includes("None"));
  m.unmount();
});

test("with Wi-Fi off the card says so, and how to turn it on", async () => {
  const m = await wifi({ info: null });
  const text = m.render().text();
  assert.ok(text.startsWith("Wi-Fi is off"), text);
  assert.ok(text.includes("Turn it on in Control Center"));
  assert.ok(glyphs(m.render()).includes("icons/wifi-off.svg"));
  m.unmount();
});

test("without Location the card says so in place of the name, and Allow Location… opens Preferences", async () => {
  const m = await wifi({ info: { ...link, ssid: null }, name: null });
  const text = m.render().text();
  assert.ok(text.startsWith("Connected"), text);
  assert.match(text, /macOS shares the network's name only with apps that have Location access/);
  assert.ok(text.includes("−58 dBm"), "the rest of the card stays");
  assert.equal(m.called("wifiName").length, 1);
  await m.fire("allow-location", "click");
  assert.equal(m.called("openPreferences").length, 1);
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

test("a failed read says Wi-Fi couldn't be read, and Try Again reads again", async () => {
  const m = await wifi({ fakes: { wifiInfo: async () => { throw new Error("nope"); }, networkRates: () => { throw new Error("nope"); } } });
  assert.ok(m.render().text().startsWith("Couldn't read Wi-Fi"));
  assert.equal(m.view.history.length, 0);
  const reads = m.called("wifiInfo").length;
  await m.fire("wifi-retry", "click");
  assert.equal(m.called("wifiInfo").length, reads + 1);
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
  assert.ok(m.cx.stopped >= 1);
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
  assert.ok(glyphs(m.render().find("copy-public-ip")).includes("icons/check.svg"));
  assert.ok(glyphs(m.render().find("copy-ip")).includes("icons/copy.svg"), "only the one clicked");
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

test("the charts: download in chartA, upload in chartB, bars 2 apart up to 28 high, zero a border mark", async () => {
  const m = await wifi();
  await m.advance(4000);
  const down = m.render().find("spark-down");
  const up = m.render().find("spark-up");
  assert.equal(down.style("gap"), 2);
  assert.equal(down.style("h"), 28);
  const drawn = (el) => el.kids.filter((k) => k.style("bg") !== t.border);
  assert.ok(drawn(down).length > 0 && drawn(down).every((k) => k.style("bg") === t.chartA));
  assert.ok(drawn(up).every((k) => k.style("bg") === t.chartB));
  assert.ok(down.kids.filter((k) => k.style("bg") === t.border).every((k) => k.style("h") === 2));
  m.unmount();
});

test("the title is the network's name, the subtitle its quality", async () => {
  const m = await wifi();
  const text = m.render().text();
  assert.ok(text.startsWith("HomeGood signal"), text);
  m.unmount();
});

// A tile's frame (the window's padding around the card) and the parts the
// layout tests look at.
const tileAt = (width, height) => wifi({ place: "tile", props: { place: "tile", width, height } });

test("a tile opening draws one column a card wide, so the window fits it", async () => {
  const m = await tileAt(468, 0);
  const tree = m.render();
  const frame = tree.find("wifi-tile");
  assert.equal(frame.style("w"), t.component.card.width);
  assert.equal("size_full" in frame.styles, false);
  assert.equal(frame.style("px"), t.component.tile.padding);
  assert.equal(frame.style("pb"), t.component.tile.padding);
  assert.equal(frame.style("pt"), undefined, "nothing on top: the title bar is above");
  assert.equal(tree.find("wifi-columns"), null);
  // Charts at their card height while it's measured.
  assert.equal(tree.find("spark-down").style("h"), 28);
  m.unmount();
});

test("a tile that has opened fills its window, and its charts take the height left", async () => {
  const m = await tileAt(420, 700);
  const tree = m.render();
  const frame = tree.find("wifi-tile");
  assert.ok("size_full" in frame.styles, "fills the window");
  assert.equal(frame.style("w"), undefined);
  assert.ok("overflow_y_scroll" in frame.styles, "scrolls when the window is shorter than its content");
  const spark = tree.find("spark-down");
  assert.ok("flex_1" in spark.styles, "the chart takes extra height");
  assert.equal(spark.style("min_h"), 28);
  assert.equal(spark.style("h"), undefined);
  // Its bars are shares of the chart's height; the zero mark stays 2.
  const drawn = spark.kids.filter((k) => k.style("bg") !== t.border);
  assert.ok(drawn.length > 0 && drawn.every((k) => /^\d+%$/.test(k.style("h"))), drawn.map((k) => k.style("h")).join());
  assert.equal(tree.find("wifi-columns"), null, "one column below 560");
  m.unmount();
});

test("in a tile from 560 wide, two equal columns: the details left, the charts right", async () => {
  const narrow = await tileAt(559, 640);
  assert.equal(narrow.render().find("wifi-columns"), null);
  narrow.unmount();
  for (const width of [560, 620, 900]) {
    const m = await tileAt(width, 640);
    const tree = m.render();
    const cols = tree.find("wifi-columns");
    assert.ok(cols, `two columns at ${width}`);
    assert.equal(cols.style("gap"), t.component.section.gap);
    // The columns are as tall as the left one, not the window: the extra
    // stays below, so the boxes end level at every height.
    assert.ok("flex_none" in cols.styles && "items_stretch" in cols.styles, "level columns, at the left column's height");
    assert.equal("flex_1" in cols.styles, false, "never stretched to the window");
    const left = tree.find("wifi-left");
    const right = tree.find("wifi-right");
    for (const col of [left, right]) {
      // Equal: both grow from nothing, and neither is held to its content.
      assert.ok("flex_1" in col.styles);
      assert.equal(col.style("min_w"), 0);
      assert.equal(col.style("w"), undefined);
    }
    assert.ok(left.find("copy-ip") && !left.find("spark-down"));
    assert.ok(right.find("spark-down") && right.find("spark-up"));
    m.unmount();
  }
});

test("the popover's card keeps its charts 28 high, in points", async () => {
  const m = await wifi();
  const spark = m.render().find("spark-down");
  assert.equal(spark.style("h"), 28);
  assert.equal("flex_1" in spark.styles, false);
  assert.ok(spark.kids.every((k) => typeof k.style("h") === "number"));
  assert.equal(m.render().find("wifi-tile"), null, "no window frame");
  m.unmount();
});

test("in two columns the charts are the left column's height, in two equal halves", async () => {
  for (const [width, height] of [[620, 520], [620, 640], [900, 640]]) {
    const m = await tileAt(width, height);
    const tree = m.render();
    const left = tree.find("wifi-left");
    // The left column sets the height: its sections don't grow.
    assert.equal(left.style("gap"), t.component.section.gap);
    assert.equal("justify_between" in left.styles, false);
    assert.equal(left.kids.length, 2);
    for (const sec of left.kids) assert.equal("flex_1" in sec.styles, false, "the left sections don't grow");
    // The charts are out of the flow, inset 0 in the right column, so the
    // right column is exactly the left's height and adds none of its own.
    const right = tree.find("wifi-right");
    assert.ok("relative" in right.styles);
    const charts = tree.find("wifi-charts");
    assert.ok("absolute" in charts.styles && "inset_0" in charts.styles);
    // In there, one box; the two charts split it equally (both flex_1 from
    // nothing, the same parts), and the note sits inside it at its foot.
    const box = tree.find("wifi-chart-box");
    assert.ok("flex_1" in box.styles);
    const [down, , up, note] = box.kids;
    for (const chart of [down, up]) assert.ok("flex_1" in chart.styles);
    assert.ok(down.find("spark-down") && up.find("spark-up"));
    for (const id of ["spark-down", "spark-up"]) {
      assert.equal(tree.find(id).style("min_h"), 28);
      assert.ok("flex_1" in tree.find(id).styles);
    }
    assert.equal(note.text(), "Last 60 seconds");
    assert.ok("flex_none" in note.styles);
    assert.equal(tree.text().split("Last 60 seconds").length, 2, "the note once");
    m.unmount();
  }
});
