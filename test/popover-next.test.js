import { test } from "node:test";
import assert from "node:assert/strict";
import { appWindows, contentFor, keepsOpen, capped } from "../mods/popover-next/pop.js";
import { popFrame } from "../mods/apps/apps.js";

const win = (title, w, h, id = 1) => ({ title, bundle_id: "com.x", app_name: "X", window_server_id: id, frame: { size: { width: w, height: h } } });
const SPACES = [
  { index: 0, windows: [win("small", 100, 100, 1), { title: "other", bundle_id: "com.y" }] },
  { index: 1, windows: [win("big", 800, 600, 2)] },
];

test("an app's windows across spaces, with their space", () => {
  assert.deepEqual(appWindows("com.x", SPACES).map((w) => [w.title, w.space]), [["small", 0], ["big", 1]]);
});

test("a routed mod shows; no route lists the windows", () => {
  assert.deepEqual(contentFor("music", [], true, 0), { mod: "music" });
  assert.deepEqual(contentFor(null, ["w"], true, 0), { list: ["w"] });
});

test("the window preview gets the biggest window, or falls back to the list", () => {
  const ws = appWindows("com.x", SPACES);
  assert.deepEqual(contentFor("window", ws, true, 5).window, { id: 2, title: "big", app: "X", opened: 5 });
  assert.ok(contentFor("window", ws, false, 5).list);
  assert.ok(contentFor("window", [], true, 5).list);
});

test("the popover opens beside the icon", () => {
  assert.deepEqual(popFrame({ x: 10, y: 100, width: 40, height: 40 }), { x: 60, y: 92, width: 300, height: 60 });
});

test("the pointer keeps it open over the icon, the popover, or the gap between", () => {
  const anchor = { x: 10, y: 100, width: 40, height: 40 };
  const pop = { x: 60, y: 92, width: 300, height: 200 };
  assert.ok(keepsOpen({ x: 20, y: 110 }, anchor, pop));
  assert.ok(keepsOpen({ x: 55, y: 110 }, anchor, pop));
  assert.ok(keepsOpen({ x: 200, y: 250 }, anchor, pop));
  assert.ok(!keepsOpen({ x: 20, y: 300 }, anchor, pop));
  assert.ok(!keepsOpen({ x: 500, y: 110 }, anchor, pop));
});

test("long lists are capped, with a count of the rest", () => {
  assert.deepEqual(capped([1, 2, 3], 2), { shown: [1, 2], more: 1 });
  assert.deepEqual(capped([1], 2), { shown: [1], more: 0 });
});
