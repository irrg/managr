import { test } from "node:test";
import assert from "node:assert/strict";
import { Swipe, target, visibleFrom, spaceTag, tagFrame } from "../mods/spaces/swipe.js";

test("a swipe switches once, when far enough and mostly one way", () => {
  const s = new Swipe();
  assert.equal(s.feed(0, 30, "started"), null);
  assert.equal(s.feed(0, 40, "moved"), 1);
  // The rest of the gesture (and its momentum) does nothing more.
  assert.equal(s.feed(0, 200, "moved"), null);
  // A new gesture, up: the previous space.
  assert.equal(s.feed(0, -70, "started"), -1);
  // Diagonal: neither.
  assert.equal(new Swipe().feed(60, 50, "started"), null);
});

test("switching stays within the spaces", () => {
  assert.equal(target(0, -1, 3), null);
  assert.equal(target(0, 1, 3), 1);
  assert.equal(target(2, 1, 3), null);
});

test("a row that fits fewer keeps the current one in view", () => {
  assert.equal(visibleFrom(0, 2, 4), 0);
  assert.equal(visibleFrom(0, 5, 4), 2);
  assert.equal(visibleFrom(3, 1, 4), 1);
});

test("a space's tag: your name for it and its shortcut", () => {
  assert.deepEqual(spaceTag(0, [{ name: "Home" }], "S0"), { title: "Home", hint: "⌥1" });
  assert.deepEqual(spaceTag(9, [], "S9"), { title: "S9", hint: null });
});

test("tags sit beside the anchor, toward the screen's middle", () => {
  const a = { x: 10, y: 100, width: 40, height: 40 };
  assert.deepEqual(tagFrame(a), { x: 60, y: 106, width: 240, height: 28 });
  assert.equal(tagFrame(a, "right").x, -240);
  assert.deepEqual(tagFrame(a, "bottom"), { x: 2, y: 62, width: 240, height: 28 });
});
