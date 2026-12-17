import { test } from "node:test";
import assert from "node:assert/strict";
import { pickSelected, statusLook } from "../mods/managr-preferences/prefs.js";

test("Preferences opens on the rail, else the first mod", () => {
  const mods = [{ name: "apps" }, { name: "rail" }];
  assert.equal(pickSelected(mods, "rail"), "rail");
  assert.equal(pickSelected(mods, "nope"), "apps");
  assert.equal(pickSelected([], "rail"), null);
});

test("a permission's look follows its status", () => {
  assert.deepEqual(statusLook("allowed"), { icon: "circle-check", tone: "good" });
  assert.deepEqual(statusLook("denied"), { icon: "circle-x", tone: "bad" });
  assert.equal(statusLook("unknown").icon, null);
});
