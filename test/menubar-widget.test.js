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
  assert.deepEqual(symbol(apple("wifi", "Wi-Fi, connected, 3 bars")), { icon: "wifi", state: "Connected", name: "Wi-Fi" });
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 1 bar")).state, "Weak signal");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 2 bars")).icon, "wifi-high");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 1 bar")).state, "Weak signal");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 0 bars")).icon, "wifi-zero");
  assert.equal(symbol(apple("wifi", "Wi-Fi, not connected")).icon, "wifi-off");
});

test("Wi-Fi's state is the network's name when known", () => {
  assert.deepEqual(symbol(apple("wifi", "Wi-Fi, connected, 3 bars"), null, "Home"), { icon: "wifi", state: "Home", name: "Wi-Fi" });
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 2 bars"), null, "Home").state, "Home");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 1 bar"), null, "Home").state, "Home · weak signal");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected"), null, "Home").state, "Home");
  // Off stays Off; unknown stays Connected.
  assert.equal(symbol(apple("wifi", "Wi-Fi, not connected"), null, "Home").state, "Off");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected, 3 bars"), null, null).state, "Connected");
  assert.equal(symbol(apple("wifi", "Wi-Fi, connected"), null, null).state, "Connected");
  assert.equal(symbol(apple("wifi", "Wi-Fi"), null, null).state, "");
  // Only Wi-Fi uses it.
  assert.equal(symbol(apple("bluetooth", "Bluetooth, on"), null, "Home").state, "On");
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
  const names = ["wifi", "wifi-high", "wifi-low", "wifi-zero", "wifi-off", "battery", "battery-full", "battery-medium", "battery-low", "battery-charging", "volume-1", "volume-2", "volume-x", "bluetooth", "bluetooth-off", "moon", "sliders-horizontal", "clock", "sparkles", "search", "music", "cast", "keyboard", "settings", "pin", "pin-off", "ellipsis", "triangle-alert"];
  for (const n of names) assert.ok(existsSync(new URL(`../app/assets/icons/${n}.svg`, import.meta.url)), n);
});

import { keyOf, routeNames, names, split, setKept, remember, MAX_HELD, due, bandSize, isKept, ghosts, needsFile } from "../mods/menubar/band.js";

const wifi = { id: "com.apple.menuextra.wifi||0", bundle: "com.apple.menuextra.wifi" };
const bat = { id: "com.apple.menuextra.battery||0", bundle: "com.apple.menuextra.battery" };
const appA = { id: "com.example.a|x|0", bundle: "com.example.a" };
const appA2 = { id: "com.example.a|x|1", bundle: "com.example.a" };

test("keys drop the first item's ordinal, keep a duplicate's", () => {
  assert.equal(keyOf(wifi), "com.apple.menuextra.wifi|");
  assert.equal(keyOf(appA), "com.example.a|x");
  assert.equal(keyOf(appA2), "com.example.a|x|1");
  assert.ok(names("com.apple.menuextra.wifi", wifi));
  assert.ok(names("com.example.a|x", appA));
  assert.ok(!names("com.example.a", appA2));
  assert.ok(names("com.example.a|x|1", appA2));
});

test("split keeps keep's order and lists the rest in order", () => {
  const { kept, rest } = split([appA, wifi, bat, appA2], ["com.apple.menuextra.battery", "com.apple.menuextra.wifi", "gone"]);
  assert.deepEqual(kept, [bat, wifi]);
  assert.deepEqual(rest, [appA, appA2]);
  assert.deepEqual(split(null, null), { kept: [], rest: [] });
});

test("setKept adds at the end and removes any way it was named", () => {
  assert.deepEqual(setKept(["com.apple.menuextra.wifi"], appA, true), ["com.apple.menuextra.wifi", "com.example.a|x"]);
  assert.deepEqual(setKept(["com.apple.menuextra.wifi", "x"], wifi, false), ["x"]);
  assert.deepEqual(setKept(["com.example.a|x"], appA, true), ["com.example.a|x"]);
});

test("remember keeps a vanished item for a while, in its place", () => {
  const first = remember([], [appA, wifi, bat], 1000);
  const folded = remember(first, [appA, bat], 2000);
  assert.deepEqual(folded.map((i) => i.id), [appA.id, wifi.id, bat.id]);
  assert.equal(folded[1].seen, 1000);
  const later = remember(folded, [appA, bat], 1000 + 60_000);
  assert.deepEqual(later.map((i) => i.id), [appA.id, bat.id]);
});

test("remember keeps what Managr hid in the menu bar for good", () => {
  const first = remember([], [appA, wifi, bat], 1000);
  const hidden = (i) => i.bundle === wifi.bundle;
  const later = remember(first, [appA, bat], 1000 + 600_000, undefined, hidden);
  assert.deepEqual(later.map((i) => i.id), [appA.id, wifi.id, bat.id]);
});

// OneDrive, hidden by Managr: its identifier was its status text, so each
// new status was a new id, and every one stayed listed for good.
test("remember drops a hidden item the newer read gave a new id", () => {
  const od = (state) => ({ id: `com.microsoft.OneDrive-mac|OneDrive\n${state}|0`, bundle: "com.microsoft.OneDrive-mac" });
  const hidden = (i) => i.bundle === "com.microsoft.OneDrive-mac";
  let list = [];
  for (let n = 0; n < 20; n++) list = remember(list, [appA, od(`Syncing ${n} files`)], 1000 + n * 2000, undefined, hidden);
  assert.deepEqual(list.map((i) => i.id), [appA.id, od("Syncing 19 files").id]);
  // Not shown for a read (the extras bar didn't answer): still listed.
  const missed = remember(list, [appA], 100_000, undefined, hidden);
  assert.equal(missed.length, 2);
});

test("remember holds at most a few dozen items that stopped showing", () => {
  let list = [];
  const stay = () => true;
  for (let n = 0; n < 100; n++) list = remember(list, [{ id: `com.x${n}||0`, bundle: `com.x${n}` }], n, undefined, stay);
  assert.ok(list.length <= 1 + MAX_HELD, `${list.length}`);
  // What Managr hid comes first; then the newest.
  const ghost = { id: "com.apple.menuextra.wifi||0", bundle: "com.apple.menuextra.wifi", seen: 0 };
  const others = Array.from({ length: 30 }, (_, n) => ({ id: `com.y${n}||0`, bundle: `com.y${n}`, seen: 5000 }));
  const kept = remember([ghost, ...others], [], 6000, undefined, (i) => i.bundle === ghost.bundle);
  assert.ok(kept.some((i) => i.id === ghost.id));
  // Items with no bundle don't stand for each other.
  const bare = remember([{ id: "a", bundle: "", seen: 0 }], [{ id: "b", bundle: "" }], 1000);
  assert.deepEqual(bare.map((i) => i.id), ["a", "b"]);
  // The newest are the ones kept.
  assert.ok(list.some((i) => i.id === "com.x98||0"));
  assert.ok(!list.some((i) => i.id === "com.x0||0"));
});

test("ghosts keep Apple's items only, with no frame", () => {
  const g = ghosts([appA, wifi]);
  assert.deepEqual(g.map((i) => i.id), [wifi.id]);
  assert.equal(g[0].frame.width, 0);
  assert.equal(needsFile("Allow the menu bar's settings file in Managr Preferences › Permissions, to hide menu bar items"), true);
  assert.equal(needsFile("Allow Managr in Privacy & Security › System & App Protection Override"), false);
  assert.equal(needsFile(null), false);
});

test("polling waits for a running read and two seconds", () => {
  assert.equal(due(0, 5000, false), true);
  assert.equal(due(4000, 5000, false), false);
  assert.equal(due(0, 5000, true), false);
});

test("band size along and across the rail", () => {
  assert.deepEqual(bandSize(4, 40, 2), { length: 166, across: 40 });
  assert.deepEqual(bandSize(3, 40, 2, true), { length: 82, across: 82 });
  assert.deepEqual(bandSize(1, 40, 2, true), { length: 40, across: 40 });
  assert.deepEqual(bandSize(0, 40, 2), { length: 0, across: 40 });
  // More counts half along the rail; wrapped, a line is its longer cell.
  assert.deepEqual(bandSize([1, 1, 0.5], 40, 2), { length: 104, across: 40 });
  assert.deepEqual(bandSize([1, 0.5], 40, 2, true), { length: 40, across: 82 });
  assert.deepEqual(bandSize([1, 1, 0.5], 40, 2, true), { length: 62, across: 82 });
  assert.deepEqual(bandSize([1, 20 / 28], 28, 0), { length: 48, across: 28 });
});

test("an item stays kept when the list is read again (new objects, same ids)", () => {
  const read = () => [
    { id: "com.apple.menuextra.battery||0", bundle: "com.apple.menuextra.battery" },
    { id: "com.basecamp.basecamp3||0", bundle: "com.basecamp.basecamp3" },
  ];
  const keep = ["com.apple.menuextra.battery", "com.basecamp.basecamp3|"];
  const first = read();
  const again = read();
  assert.equal(isKept(again, keep, first[1]), true);
  // Moving it to More, from the object the card held on to, takes it out.
  const after = setKept(keep, first[1], !isKept(again, keep, first[1]));
  assert.deepEqual(after, ["com.apple.menuextra.battery"]);
  assert.equal(isKept(read(), after, first[1]), false);
});

test("a title on two lines is a name and a state", async () => {
  const { titleParts, label } = await import("../mods/menubar/entries.js");
  const item = { title: "OneDrive\nBacked up and synced", app: "OneDrive" };
  assert.deepEqual(titleParts(item), { name: "OneDrive", state: "Backed up and synced" });
  assert.equal(label(item), "OneDrive");
  assert.deepEqual(titleParts({ app: "Itsyhome" }), { name: "Itsyhome", state: null });
});

test("Managr's own menu bar item never shows in the band", async () => {
  const { notManagr } = await import("../mods/menubar/band.js");
  assert.deepEqual(notManagr([{ bundle: "dev.irrg.managr" }, { bundle: "com.apple.menuextra.wifi" }]), [{ bundle: "com.apple.menuextra.wifi" }]);
});

test("a wide band row: name and state, the clock as the time", async () => {
  const { bandLine } = await import("../mods/menubar/entries.js");
  assert.deepEqual(bandLine({ title: "OneDrive\nBacked up and synced" }, null), { name: "OneDrive", state: "Backed up and synced" });
  assert.deepEqual(bandLine({}, { icon: "wifi", name: "Wi-Fi", state: "Connected" }), { name: "Wi-Fi", state: "Connected" });
  const at = new Date(2026, 11, 20, 19, 24);
  assert.equal(bandLine({}, { icon: "clock", name: "Clock" }, at).name, "7:24 PM");
  assert.equal(bandLine({}, { icon: "clock" }, new Date(2026, 11, 20, 0, 5)).name, "12:05 AM");
});

import { titleParts, describable, withDescriptions, bandLine } from "../mods/menubar/entries.js";

test("a describer's answer goes over the title", () => {
  const od = { id: "com.microsoft.OneDrive-mac|od|0", bundle: "com.microsoft.OneDrive-mac", title: "OneDrive\nBacked up and synced" };
  assert.deepEqual(titleParts(od), { name: "OneDrive", state: "Backed up and synced" });
  const [synced] = withDescriptions([od], [{ name: "OneDrive", state: "Synced" }]);
  assert.deepEqual(titleParts(synced), { name: "OneDrive", state: "Synced" });
  // No icon: still drawn with its app's icon.
  assert.equal(symbol(synced), null);
  assert.deepEqual(bandLine(synced, symbol(synced)), { name: "OneDrive", state: "Synced" });
  // An icon makes it a symbol.
  const [paused] = withDescriptions([od], [{ state: "Paused", icon: "pause" }]);
  assert.deepEqual(symbol(paused), { icon: "pause", name: "OneDrive", state: "Paused" });
  // Name only: the title's state stays; an empty state clears it.
  assert.deepEqual(titleParts(withDescriptions([od], [{ name: "OD" }])[0]), { name: "OD", state: "Backed up and synced" });
  assert.deepEqual(titleParts(withDescriptions([od], [{ state: "" }])[0]), { name: "OneDrive", state: null });
});

test("a describer can rename Apple's items and keep their symbol", () => {
  const wifi = { id: "com.apple.menuextra.wifi", bundle: "com.apple.menuextra.wifi", title: "Wi-Fi, connected, 3 bars" };
  const [d] = withDescriptions([wifi], [{ name: "Network" }]);
  assert.deepEqual(symbol(d), { icon: "wifi", name: "Network", state: "Connected" });
});

test("descriptions line up with items and a new read replaces old ones", () => {
  const a = { id: "a|x|0", bundle: "a", title: "A" };
  const b = { id: "b|y|0", bundle: "b", title: "B" };
  const once = withDescriptions([a, b], [null, { state: "Up" }]);
  assert.equal(once[0].described, undefined);
  assert.deepEqual(once[1].described, { state: "Up" });
  // Short, missing or odd answers leave items undescribed.
  assert.deepEqual(withDescriptions(once, undefined).map((i) => i.described), [undefined, undefined]);
  assert.deepEqual(withDescriptions([a], ["Up"]).map((i) => i.described), [undefined]);
  assert.notEqual(fingerprint(once), fingerprint([a, b]));
  assert.deepEqual(describable(b), { id: "b|y|0", bundle: "b", app: "", ident: "y", title: "B" });
});

test("an item's names for routes: key, id, bundle", () => {
  assert.deepEqual(routeNames({ id: "com.apple.menuextra.wifi|wifi|0", bundle: "com.apple.menuextra.wifi" }), ["com.apple.menuextra.wifi|wifi", "com.apple.menuextra.wifi|wifi|0", "com.apple.menuextra.wifi"]);
  // A second of the same: its full id is its key.
  assert.deepEqual(routeNames({ id: "com.x|y|1", bundle: "com.x" }), ["com.x|y|1", "com.x"]);
  assert.deepEqual(routeNames({}), []);
});
