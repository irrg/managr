import { test } from "node:test";
import assert from "node:assert/strict";
import { check, sigName, stName } from "../lib/signals.js";

const ok = { source: "herdr", id: "x", kind: "finished", title: "Done" };

test("valid signals pass", () => {
  check(ok);
  check({ ...ok, urgency: "high", actions: [{ type: "open-url", url: "https://a" }] });
});

test("required fields", () => {
  for (const f of ["source", "id", "kind", "title"]) {
    assert.throws(() => check({ ...ok, [f]: "" }), new RegExp(f));
  }
});

test("bad urgency and actions", () => {
  assert.throws(() => check({ ...ok, urgency: "now" }), /urgency/);
  assert.throws(() => check({ ...ok, actions: [{ type: "explode" }] }), /unknown action/);
  assert.throws(() => check({ ...ok, actions: [{ type: "focus-pane" }] }), /terminal/);
});

test("names are stable and checked", () => {
  assert.equal(sigName("herdr", "a"), sigName("herdr", "a"));
  assert.notEqual(sigName("herdr", "a"), sigName("herdr", "b"));
  assert.match(sigName("herdr", "a"), /^sig\.herdr\.[0-9a-f]{10}$/);
  assert.equal(stName("herdr", "a").slice(3), sigName("herdr", "a").slice(4));
  assert.throws(() => sigName("Bad Source", "a"), /bad source/);
  assert.throws(() => sigName("herdr", ""), /missing id/);
});
