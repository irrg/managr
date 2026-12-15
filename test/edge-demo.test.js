import { test } from "node:test";
import assert from "node:assert/strict";
import { edgeFrame, dragWidth, withAlpha, MIN, MAX } from "../mods/edge-demo/edge.js";

test("the frame hugs the left edge of the visible area", () => {
  assert.deepEqual(edgeFrame({ x: 0, y: 33, width: 1728, height: 1084 }, 62), { x: 0, y: 33, width: 62, height: 1084 });
});

test("dragging the inner edge right widens, within limits", () => {
  const drag = { x: 62, width: 62 };
  assert.equal(dragWidth(drag, 82), 82);
  assert.equal(dragWidth(drag, 30), MIN);
  assert.equal(dragWidth(drag, 1700), MAX);
});

test("withAlpha replaces the alpha", () => {
  assert.equal(withAlpha("#272524ff", 0.5), "#27252480");
  assert.equal(withAlpha("#ffffff", 0), "#ffffff00");
});
