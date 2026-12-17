import { test } from "node:test";
import assert from "node:assert/strict";
import { rows, label, fingerprint, symbol } from "../mods/menubar/entries.js";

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

const apple = (name, title) => ({ id: `com.apple.menuextra.${name}||0`, bundle: `com.apple.menuextra.${name}`, title });

test("Wi-Fi symbols follow bars and state", () => {
  assert.deepEqual(symbol(apple("wifi", "Wi-Fi, connected, 3 bars")), { icon: "wifi", state: "3 bars", name: "Wi-Fi" });
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 2 bars")).icon, "wifi-high");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 1 bar")).state, "1 bar");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 0 bars")).icon, "wifi-zero");
  assert.equal(symbol(apple("wifi", "Wi-Fi, not connected")).icon, "wifi-off");
});

test("battery, sound and Bluetooth", () => {
  assert.deepEqual(symbol(apple("battery", "Battery"), { percent: 82, charging: false, plugged: false }), { icon: "battery-full", state: "82%", name: "Battery" });
  assert.equal(symbol(apple("battery", "Battery"), { percent: 50, charging: true, plugged: true }).icon, "battery-charging");
  assert.equal(symbol(apple("battery", "Battery, 20%")).icon, "battery-low");
  assert.deepEqual(symbol(apple("sound", "Sound, 40%")), { icon: "volume-1", state: "40%", name: "Sound" });
  assert.equal(symbol(apple("sound", "Sound, 80%")).icon, "volume-2");
  assert.equal(symbol(apple("sound", "Sound, 0%")).icon, "volume-x");
  assert.deepEqual(symbol(apple("bluetooth", "Bluetooth, on")), { icon: "bluetooth", state: "On", name: "Bluetooth" });
  assert.equal(symbol(apple("bluetooth", "Bluetooth, off")).icon, "bluetooth-off");
});

test("other Apple items, unknown ones and apps", () => {
  assert.equal(symbol(apple("focusmode", "Focus")).icon, "moon");
  assert.equal(symbol(apple("controlcenter", "Control Center")).icon, "sliders-horizontal");
  assert.equal(symbol(apple("clock", "Thu 17 Dec 09:41")).icon, "clock");
  assert.equal(symbol(apple("spotlight", "Spotlight")).icon, "search");
  assert.equal(symbol(apple("textinput", "Input, ABC")).icon, "keyboard");
  assert.equal(symbol(apple("mystery", "Mystery")), null);
  assert.equal(symbol({ id: "com.example.app||0", bundle: "com.example.app", title: "App" }), null);
});

test("every symbol's icon ships", async () => {
  const { existsSync } = await import("node:fs");
  const names = ["wifi", "wifi-high", "wifi-low", "wifi-zero", "wifi-off", "battery", "battery-full", "battery-medium", "battery-low", "battery-charging", "volume-1", "volume-2", "volume-x", "bluetooth", "bluetooth-off", "moon", "sliders-horizontal", "clock", "sparkles", "search", "music", "cast", "keyboard", "settings"];
  for (const n of names) assert.ok(existsSync(new URL(`../app/assets/icons/${n}.svg`, import.meta.url)), n);
});
