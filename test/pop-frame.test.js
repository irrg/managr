// The rail and apps mods each keep a copy of popFrame (mods can't import
// each other): they must give the same frames.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as rail from "../mods/rail/rail.js";
import * as apps from "../mods/apps/apps.js";

test("the rail's and apps' popFrame match", () => {
  assert.equal(rail.POP_WIDTH, apps.POP_WIDTH);
  const anchors = [
    { x: 10, y: 100, width: 40, height: 40 },
    { x: 1680, y: 517, width: 48, height: 48 },
    { x: 900, y: 1100, width: 32, height: 32 },
  ];
  for (const anchor of anchors) {
    for (const side of [undefined, "left", "right", "bottom"]) {
      assert.deepEqual(rail.popFrame(anchor, side), apps.popFrame(anchor, side), `${side} at ${JSON.stringify(anchor)}`);
    }
  }
});

test("the menu bar band's popFrame and tagFrame match the rail's and the spaces'", async () => {
  const band = await import("../mods/menubar/band.js");
  const spaces = await import("../mods/spaces/swipe.js");
  assert.equal(band.POP_WIDTH, rail.POP_WIDTH);
  assert.equal(band.TAG_WIDTH, spaces.TAG_WIDTH);
  const anchor = { x: 900, y: 1100, width: 32, height: 32 };
  for (const side of [undefined, "left", "right", "bottom"]) {
    assert.deepEqual(band.popFrame(anchor, side), rail.popFrame(anchor, side));
    assert.deepEqual(band.tagFrame(anchor, side), spaces.tagFrame(anchor, side));
  }
});
