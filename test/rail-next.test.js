import { test } from "node:test";
import assert from "node:assert/strict";
import { edgeFrame, dragWidth, withAlpha, withBadges, menuFrame, MIN, MAX } from "../mods/edge-demo/edge.js";
import { menuItems, windowsOf, outside } from "../mods/edge-menu/menu.js";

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

test("helpers are left out and badges match by name", () => {
  const apps = [
    { name: "Fastmail", bundle: "com.fastmail", helper: false },
    { name: "Warn", bundle: "com.apple.warn", helper: true },
    { name: "Music", bundle: "com.apple.Music", helper: false },
  ];
  const shown = withBadges(apps, [{ name: "Fastmail", badge: "2" }]);
  assert.deepEqual(shown.map((a) => [a.name, a.badge]), [["Fastmail", "2"], ["Music", null]]);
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
