import { test } from "node:test";
import assert from "node:assert/strict";
import { orphans, fingerprint } from "../mods/preferences/orphans.js";

test("orphans are the signals without an app, in the bus's order", () => {
  const list = [
    { source: "a", id: "1", app: "com.googlecode.iterm2", updated: "x" },
    { source: "b", id: "2", updated: "x" },
    { source: "c", id: "3", app: "", updated: "x" },
  ];
  assert.deepEqual(orphans(list).map((s) => s.id), ["2", "3"]);
  assert.deepEqual(orphans(undefined), []);
});

test("the fingerprint changes when a signal is sent again", () => {
  const before = fingerprint([{ source: "a", id: "1", updated: "2026-12-14T10:00:00Z" }]);
  const after = fingerprint([{ source: "a", id: "1", updated: "2026-12-14T11:00:00Z" }]);
  assert.notEqual(before, after);
  assert.equal(fingerprint([]), "");
});
