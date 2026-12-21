// The OneDrive status describer: OneDrive's menu bar title to a short line.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe } from "../mods/onedrive-status/describe.js";

const say = (status) => describe({ bundle: "com.microsoft.OneDrive-mac", title: `OneDrive\n${status}` });

test("done is Synced", () => {
  assert.deepEqual(say("Backed up and synced"), { name: "OneDrive", state: "Synced" });
  assert.deepEqual(say("Up to date"), { name: "OneDrive", state: "Synced" });
});

test("work in progress is Syncing", () => {
  for (const s of ["Syncing…", "Uploading 3 files", "Downloading 12 files", "Processing changes"]) {
    assert.deepEqual(say(s), { name: "OneDrive", state: "Syncing" }, s);
  }
});

test("Paused has the pause icon", () => {
  assert.deepEqual(say("Paused"), { name: "OneDrive", state: "Paused", icon: "pause" });
  assert.deepEqual(say("Syncing paused"), { name: "OneDrive", state: "Paused", icon: "pause" });
});

test("sign-in and errors need attention", () => {
  for (const s of ["Sign in", "You're signed out", "Sync error", "Can't sync", "Your OneDrive is full"]) {
    assert.deepEqual(say(s), { name: "OneDrive", state: "Needs attention", icon: "triangle-alert" }, s);
  }
});

test("anything else keeps OneDrive's words, under a short name", () => {
  assert.deepEqual(say("Something new"), { name: "OneDrive" });
  assert.deepEqual(describe({ bundle: "com.microsoft.OneDrive-mac", title: "" }), { name: "OneDrive" });
  assert.deepEqual(describe(null), { name: "OneDrive" });
});

test("describes OneDrive's items, imports nothing, and its icons ship", () => {
  const dir = new URL("../mods/onedrive-status/", import.meta.url);
  const m = JSON.parse(readFileSync(new URL("mod.json", dir), "utf8"));
  assert.ok(m.describes.includes("com.microsoft.OneDrive-mac"));
  assert.doesNotMatch(readFileSync(new URL("describe.js", dir), "utf8"), /^\s*import\b/m);
  for (const icon of ["pause", "triangle-alert", m.icon]) {
    assert.ok(readFileSync(new URL(`../app/assets/icons/${icon}.svg`, new URL("../", dir))), icon);
  }
});
