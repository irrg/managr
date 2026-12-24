import { test } from "node:test";
import assert from "node:assert/strict";
import { interval, due, seed, askName, linkOf, quality, icon, rate, band, speed, dbm, push, bars, slots, layout, WINDOW_MS } from "../mods/wifi/wifi.js";
import { PUBLIC_HIDDEN, netOf, sameNet, askPublic, gotPublic, hidePublic, onNet } from "../mods/wifi/wifi.js";

test("the refresh setting falls back and is kept in range", () => {
  assert.equal(interval(2), 2000);
  assert.equal(interval("5"), 5000);
  assert.equal(interval(0.5), 2000);
  assert.equal(interval("x"), 2000);
  assert.equal(interval(null), 2000);
  assert.equal(interval(600), 60000);
});

test("a read is due at the interval, allowing for a late tick", () => {
  assert.equal(due(2000, 0, 2000), true);
  assert.equal(due(1990, 0, 2000), true);
  assert.equal(due(1000, 0, 2000), false);
});

test("signal quality in words", () => {
  assert.equal(quality(-50), "Excellent");
  assert.equal(quality(-55), "Excellent");
  assert.equal(quality(-60), "Good");
  assert.equal(quality(-70), "Fair");
  assert.equal(quality(-80), "Poor");
  assert.equal(quality(undefined), null);
  assert.equal(quality(NaN), null);
});

test("the rail's icon follows the quality", () => {
  assert.equal(icon(null), "wifi-off");
  assert.equal(icon({ rssi: -50 }), "wifi");
  assert.equal(icon({ rssi: -60 }), "wifi-high");
  assert.equal(icon({ rssi: -70 }), "wifi-low");
  assert.equal(icon({ rssi: -90 }), "wifi-zero");
  assert.equal(icon({}), "wifi-zero");
});

test("rates in powers of 1000", () => {
  assert.equal(rate(0), "0 B/s");
  assert.equal(rate(999), "999 B/s");
  assert.equal(rate(1500), "1.5 KB/s");
  assert.equal(rate(250_000), "250 KB/s");
  assert.equal(rate(999_700), "1.0 MB/s");
  assert.equal(rate(99_960), "100 KB/s");
  assert.equal(rate(12_340_000), "12.3 MB/s");
  assert.equal(rate(5e12), "5000 GB/s");
  assert.equal(rate(null), "–");
  assert.equal(rate(-1), "–");
});

test("band, speed and dBm", () => {
  assert.equal(band("5"), "5 GHz");
  assert.equal(band(null), "–");
  assert.equal(speed(866.7), "867 Mbps");
  assert.equal(speed(undefined), "–");
  assert.equal(dbm(-61.4), "−61 dBm");
  assert.equal(dbm(3), "3 dBm");
  assert.equal(dbm(null), "–");
});

test("one slot per sample across the minute", () => {
  assert.equal(slots(2000), 30);
  assert.equal(slots(1000), 60);
  assert.equal(slots(60000), 1);
  assert.equal(slots(7000), 9);
});

test("the history keeps a minute and skips samples without rates", () => {
  let h = [];
  h = push(h, { at: 0, up: null, down: null });
  assert.equal(h.length, 0);
  for (let at = 0; at <= 120_000; at += 2000) h = push(h, { at, up: 1, down: 2 });
  assert.equal(h.length, 30);
  assert.ok(h.every((s) => 120_000 - s.at < WINDOW_MS));
  assert.equal(h.at(-1).at, 120_000);
  // At the fastest refresh, never more than a minute's worth.
  let fast = [];
  for (let at = 0; at <= 200_000; at += 1000) fast = push(fast, { at, up: 1, down: 1 });
  assert.equal(fast.length, 60);
  assert.deepEqual(push("junk", { at: 5, up: 1, down: 1 }), [{ at: 5, up: 1, down: 1 }]);
});

test("bars fill from the right, one per sample", () => {
  const h = [
    { at: 0, up: 0, down: 100 },
    { at: 2000, up: 50, down: 400 },
    { at: 4000, up: 10, down: 200 },
  ];
  const down = bars(h, "down", 20, 30);
  assert.equal(down.length, 30);
  assert.deepEqual(down.slice(0, 27), Array(27).fill(null));
  assert.deepEqual(down.slice(27), [5, 20, 10]);
  // Zero stays zero; anything above it is at least 1.
  assert.deepEqual(bars([{ up: 0 }, { up: 1 }, { up: 1000 }], "up", 20, 3), [0, 1, 20]);
  // A full window shows the latest samples.
  const full = Array.from({ length: 40 }, (_, i) => ({ down: i }));
  const b = bars(full, "down", 39, 30);
  assert.equal(b.length, 30);
  assert.equal(b.at(-1), 39);
  assert.equal(b[0], 10);
  assert.deepEqual(bars([], "down", 20, 3), [null, null, null]);
});

test("a late copy starts from the shared history, and its rates while fresh", () => {
  const history = [{ at: -60_000, up: 5, down: 5 }, { at: 9_000, up: 1, down: 2 }];
  const theirs = { at: 10_000, history, rates: { up: 1, down: 2 } };
  assert.deepEqual(seed(theirs, 11_000, 2000), { history: [{ at: 9_000, up: 1, down: 2 }], rates: { up: 1, down: 2 } });
  // Stale rates aren't shown; the history still is, within the minute.
  assert.deepEqual(seed(theirs, 13_000, 2000), { history: [{ at: 9_000, up: 1, down: 2 }], rates: null });
  assert.deepEqual(seed(theirs, 70_000, 2000).history, []);
  // Not ours, or dated in the future: nothing.
  const none = { history: [], rates: null };
  assert.deepEqual(seed({ ...theirs, at: 20_000 }, 11_000, 2000), none);
  assert.deepEqual(seed({ at: 10_000 }, 11_000, 2000), none);
  assert.deepEqual(seed(null, 11_000, 2000), none);
  assert.deepEqual(seed("x", 11_000, 2000), none);
  assert.deepEqual(seed({ ...theirs, rates: { up: "1", down: 2 } }, 11_000, 2000).rates, null);
});

test("the name is asked for only where it shows, and seldom", () => {
  const info = { ssid: null, interface: "en0", channel: 1, router: "r", ip: "i" };
  assert.equal(askName("rail", info, null, 0), false);
  assert.equal(askName("popover", null, null, 0), false);
  assert.equal(askName("popover", { ...info, ssid: "Home" }, null, 0), false);
  assert.equal(askName("popover", info, null, 0), true);
  const asked = { link: linkOf(info), at: 0 };
  assert.equal(askName("tile", info, asked, 10_000), false);
  assert.equal(askName("tile", info, asked, 30_000), true);
  assert.equal(askName("tile", { ...info, channel: 36 }, asked, 10_000), true);
});

const home = { ssid: "Home", interface: "en0", channel: 149, ip: "192.168.1.23", router: "192.168.1.1" };

test("the public IP is hidden until asked, and one click is one ask", () => {
  assert.equal(PUBLIC_HIDDEN.state, "hidden");
  const net = netOf(home, "Home");
  const asking = askPublic(PUBLIC_HIDDEN, net);
  assert.equal(asking.state, "asking");
  assert.equal(asking.n, 1);
  // A second click while asking is no second ask.
  assert.equal(askPublic(asking, net), asking);
  const shown = gotPublic(asking, 1, { ip: "203.0.113.7", family: "IPv4", at: 1 });
  assert.deepEqual(shown, { state: "shown", ip: "203.0.113.7", family: "IPv4", net, n: 1 });
  // Try Again after a failure is a new ask.
  const failed = gotPublic(asking, 1, null);
  assert.equal(failed.state, "failed");
  assert.equal(askPublic(failed, net).n, 2);
});

test("an answer that isn't an address, or is late, doesn't show", () => {
  const asking = askPublic(PUBLIC_HIDDEN, netOf(home, null));
  for (const bad of [null, undefined, {}, { ip: "" }, { ip: 7 }, { ip: "x".repeat(46) }]) {
    assert.equal(gotPublic(asking, 1, bad).state, "failed", JSON.stringify(bad));
  }
  // Hidden (or replaced) since: the answer is dropped.
  const hidden = hidePublic(asking);
  assert.equal(gotPublic(hidden, 1, { ip: "203.0.113.7" }), hidden);
  assert.equal(gotPublic(asking, 2, { ip: "203.0.113.7" }), asking);
});

test("the public IP clears when the network changes, and on Hide", () => {
  const net = netOf(home, "Home");
  const shown = gotPublic(askPublic(PUBLIC_HIDDEN, net), 1, { ip: "203.0.113.7" });
  assert.equal(onNet(shown, netOf(home, "Home")), shown);
  // The name learned since (Location allowed) is the same network.
  assert.equal(onNet(gotPublic(askPublic(PUBLIC_HIDDEN, netOf(home, null)), 1, { ip: "203.0.113.7" }), net).state, "shown");
  for (const other of [netOf({ ...home, ip: "10.0.0.2" }, "Home"), netOf({ ...home, router: "10.0.0.1" }, "Home"), netOf(home, "Office"), null]) {
    assert.equal(onNet(shown, other).state, "hidden", JSON.stringify(other));
  }
  // An ask in flight clears too, and its answer is then dropped.
  const asking = askPublic(PUBLIC_HIDDEN, net);
  const moved = onNet(asking, null);
  assert.equal(moved.state, "hidden");
  assert.equal(gotPublic(moved, asking.n, { ip: "203.0.113.7" }).state, "hidden");
  const hidden = hidePublic(shown);
  assert.equal(hidden.state, "hidden");
  assert.equal(hidden.ip, undefined);
  assert.equal(onNet(hidden, null), hidden);
  assert.equal(sameNet(null, net), false);
});

test("the card's layout: a card, a tile opening, then one column or from 560 wide two", () => {
  assert.equal(layout("popover", 300, 400), "card");
  assert.equal(layout("tile", 900, 0), "opening");
  assert.equal(layout("tile", 900, undefined), "opening");
  assert.equal(layout("tile", 559, 640), "column");
  assert.equal(layout("tile", 560, 640), "columns");
  assert.equal(layout("tile", 900, 640), "columns");
});
