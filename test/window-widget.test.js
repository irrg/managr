import { test } from "node:test";
import assert from "node:assert/strict";
import { fit } from "../widgets/window/fit.js";

test("wide windows fill the width", () => {
  assert.deepEqual(fit(1440, 900, 276, 200), { width: 276, height: 173 });
});

test("tall windows fit the height", () => {
  assert.deepEqual(fit(800, 1200, 276, 200), { width: 133, height: 200 });
});

test("small pictures aren't enlarged, and empty ones don't break", () => {
  assert.deepEqual(fit(100, 50, 276, 200), { width: 100, height: 50 });
  assert.equal(fit(0, 0, 276, 200).height, 0);
});
