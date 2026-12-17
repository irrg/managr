import { test } from "node:test";
import assert from "node:assert/strict";
import { rows, label, fingerprint } from "../mods/menubar/entries.js";

const menu = [
  { title: "About", enabled: true, checked: false, index: 0 },
  { title: "", enabled: false, checked: false, index: 1 },
  { title: "Mode", enabled: true, checked: false, index: 2, children: [{ title: "Dark", enabled: true, checked: true, index: 0 }] },
  { title: "", enabled: false, checked: false, index: 3 },
];

test("rows keep indexes as paths and drop edge separators", () => {
  const r = rows(menu);
  assert.deepEqual(r.map((x) => x.key), ["0", "1", "2"]);
  assert.equal(r[1].separator, true);
  assert.equal(r[2].submenu, true);
});

test("an open submenu shows indented, with full paths", () => {
  const r = rows(menu, new Set(["2"]));
  const dark = r.find((x) => x.title === "Dark");
  assert.deepEqual(dark.path, [2, 0]);
  assert.equal(dark.depth, 1);
  assert.equal(dark.checked, true);
});

test("labels and fingerprints", () => {
  assert.equal(label({ title: "", app: "Wi-Fi" }), "Wi-Fi");
  assert.equal(fingerprint([{ id: "a|0", title: "x" }]), "a|0:x");
  assert.equal(fingerprint(null), "");
});
