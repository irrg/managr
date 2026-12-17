import { test } from "node:test";
import assert from "node:assert/strict";
import { ghostFrame } from "../mods/drag-ghost/ghost.js";

test("the ghost's icon is centered on the pointer", () => {
  assert.deepEqual(ghostFrame({ x: 100, y: 200 }, 40), { x: 80, y: 180, width: 80, height: 64 });
  // Big icons widen it past the room for "Remove".
  assert.deepEqual(ghostFrame({ x: 100, y: 200 }, 96), { x: 52, y: 152, width: 96, height: 120 });
  assert.deepEqual(ghostFrame({ x: 0, y: 0 }), ghostFrame({ x: 0, y: 0 }, 40));
});
