// The rail and apps mods each keep a copy of popFrame (mods can't import
// each other): they must give the same frames. So with menuFrame, for the
// rail's section menu.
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

test("the rail's and apps' menuFrame match", () => {
  assert.equal(rail.MENU_WIDTH, apps.MENU_WIDTH);
  for (const anchor of [{ x: 10, y: 100, width: 62, height: 1 }, { x: 900, y: 1100, width: 1, height: 62 }]) {
    for (const side of [undefined, "left", "right", "bottom"]) assert.deepEqual(rail.menuFrame(anchor, side), apps.menuFrame(anchor, side));
  }
});
