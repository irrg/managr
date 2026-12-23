import { test } from "node:test";
import assert from "node:assert/strict";
import { interval, due, follow, askName, linkOf, quality, icon, rate, band, speed, dbm, push, bars, slots, WINDOW_MS } from "../mods/wifi/wifi.js";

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
  assert.equal(dbm(-61.4), "-61 dBm");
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

test("one copy samples; the others follow it while it's fresh", () => {
  const theirs = { at: 10_000, by: 1, history: [] };
  assert.equal(follow(theirs, 2, 11_000, 2000), true);
  assert.equal(follow(theirs, 1, 11_000, 2000), false);
  assert.equal(follow(theirs, 2, 13_000, 2000), false);
  assert.equal(follow({ ...theirs, at: 20_000 }, 2, 11_000, 2000), false);
  assert.equal(follow({ at: 10_000, by: 1 }, 2, 11_000, 2000), false);
  assert.equal(follow(null, 2, 11_000, 2000), false);
  assert.equal(follow("x", 2, 11_000, 2000), false);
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
