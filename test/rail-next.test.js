import { test } from "node:test";
import assert from "node:assert/strict";
import { edgeFrame, dragWidth, withAlpha, children, MIN, MAX } from "../mods/rail-next/rail.js";
import { appsFor, menuFrame } from "../mods/apps/apps.js";
import { menuItems, windowsOf, outside } from "../mods/app-menu/menu.js";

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

const RUNNING = [
  { name: "Fastmail", bundle: "com.fastmail", helper: false },
  { name: "Warn", bundle: "com.apple.warn", helper: true },
  { name: "Music", bundle: "com.apple.Music", helper: false },
];
const icon = (b) => `app-icons/${b}.png`;

test("running: helpers are left out and badges match by name", () => {
  const shown = appsFor("running", RUNNING, [], [{ name: "Fastmail", badge: "2" }], icon);
  assert.deepEqual(shown.map((a) => [a.name, a.badge]), [["Fastmail", "2"], ["Music", null]]);
});

test("pinned: in pinned order, running or not", () => {
  const shown = appsFor("pinned", RUNNING, ["com.apple.iCal", "com.fastmail"], [], icon);
  assert.deepEqual(shown.map((a) => [a.bundle, a.running]), [["com.apple.iCal", false], ["com.fastmail", true]]);
  assert.equal(shown[0].icon, "app-icons/com.apple.iCal.png");
});

test("unpinned: running apps that aren't pinned", () => {
  const shown = appsFor("unpinned", RUNNING, ["com.fastmail"], [], icon);
  assert.deepEqual(shown.map((a) => a.name), ["Music"]);
});

test("the container's items: mods with keys and props, lines, junk dropped", () => {
  const frame = { x: 0, y: 33, width: 62, height: 1000 };
  const got = children([{ mod: "a", props: { holds: "pinned" } }, { line: true }, { nope: 1 }, null, { mod: "b" }], frame, 62);
  assert.deepEqual(got, [
    { mod: "a", key: "item-0", props: { holds: "pinned", frame, width: 62, side: "left" } },
    { line: true, key: "line-1" },
    { mod: "b", key: "item-4", props: { frame, width: 62, side: "left" } },
  ]);
  assert.deepEqual(children(undefined, frame, 62), []);
});

test("the menu opens beside the icon, sized to its rows", () => {
  assert.deepEqual(menuFrame({ x: 10, y: 100, width: 40, height: 40 }, 3), { x: 56, y: 100, width: 180, height: 96 });
});

test("menu items follow the app's state", () => {
  assert.deepEqual(menuItems({ hidden: true }).map((i) => i.title), ["Show", "Hide", "Quit"]);
  assert.equal(menuItems({ hidden: false })[0].title, "Bring Forward");
});

test("a press outside the menu's frame is outside", () => {
  const f = { x: 56, y: 100, width: 180, height: 96 };
  assert.equal(outside(f, { x: 60, y: 120 }), false);
  assert.equal(outside(f, { x: 20, y: 120 }), true);
});

test("the menu offers a move to every other space", () => {
  const spaces = [{ index: 0, name: "Main", is_active: true, windows: [] }, { index: 1, name: "Mail", is_active: false, windows: [] }];
  assert.deepEqual(menuItems({ hidden: false }, spaces).slice(3), [{ id: "move:1", title: "Move to Mail" }]);
});

test("an app's windows are found on every space", () => {
  const spaces = [
    { windows: [{ bundle_id: "a", window_server_id: 1 }, { bundle_id: "b", window_server_id: 2 }] },
    { windows: [{ bundle_id: "a", window_server_id: 3 }, { bundle_id: "a" }] },
  ];
  assert.deepEqual(windowsOf("a", spaces), [1, 3]);
});
