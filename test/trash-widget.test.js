import { test } from "node:test";
import assert from "node:assert/strict";
import { describe, parseCount, interval } from "../mods/trash/count.js";

test("describes the count in words", () => {
  assert.equal(describe(0), "Empty");
  assert.equal(describe(1), "1 item");
  assert.equal(describe(12), "12 items");
  assert.equal(describe(null), "");
});

test("reads Finder's answer, or nothing", () => {
  assert.equal(parseCount(" 7\n"), 7);
  assert.equal(parseCount("nope"), null);
  assert.equal(parseCount("-1"), null);
});

test("refresh interval falls back when the setting is bad", () => {
  assert.equal(interval(10), 10000);
  assert.equal(interval(1), 5000);
  assert.equal(interval("x"), 5000);
});
