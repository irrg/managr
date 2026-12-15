import { test } from "node:test";
import assert from "node:assert/strict";
import { railFrame, dragIcon, snapIcon, thickness, withAlpha, sections, endItems, hiddenFrame, touchesEdge, inside, gap, gapsFor, EXPANDED } from "../mods/rail-next/rail.js";
import { appsFor, menuFrame, routedProps } from "../mods/apps/apps.js";
import { menuItems, windowsOf, outside } from "../mods/app-menu/menu.js";

test("the frame follows the Rust Rail's settings", () => {
  const v = { x: 0, y: 33, width: 1728, height: 1084 };
  // Flush, filling the edge.
  assert.deepEqual(railFrame(v, { margin: 0 }), { x: 0, y: 33, width: 62, height: 1084 });
  assert.deepEqual(railFrame(v, { side: "right", margin: 0 }), { x: 1666, y: 33, width: 62, height: 1084 });
  assert.deepEqual(railFrame(v, { side: "bottom", margin: 0 }), { x: 0, y: 1055, width: 1728, height: 62 });
  // The default margin of 5 on every edge.
  assert.deepEqual(railFrame(v), { x: 5, y: 38, width: 62, height: 1074 });
  // Shorter, where position says: start is the top, end the bottom.
  assert.deepEqual(railFrame(v, { length: 1010 }), { x: 5, y: 70, width: 62, height: 1010 });
  assert.equal(railFrame(v, { length: 1010, position: "start" }).y, 38);
  assert.equal(railFrame(v, { length: 1010, position: "end" }).y, 102);
  assert.equal(railFrame(v, { side: "bottom", length: 600, position: "end" }).x, 1123);
  // Never shorter than 160 or longer than the edge.
  assert.equal(railFrame(v, { length: 20 }).height, 160);
  assert.equal(railFrame(v, { length: 5000 }).height, 1074);
  // Thicker with bigger icons.
  assert.equal(railFrame(v, { icon: 64 }).width, 99);
});

test("icon sizes snap to 4 pt steps between 32 and 64", () => {
  assert.equal(snapIcon(42), 44);
  assert.equal(snapIcon(10), 32);
  assert.equal(snapIcon(100), 64);
  assert.equal(snapIcon(undefined), 40);
  assert.equal(thickness(40), 62);
});

test("dragging the inner edge toward the middle grows the icons, in steps", () => {
  const drag = { x: 62, y: 500, icon: 40 };
  assert.equal(dragIcon(drag, { x: 70, y: 500 }), 44);
  assert.equal(dragIcon(drag, { x: 0, y: 500 }), 32);
  assert.equal(dragIcon(drag, { x: 1700, y: 500 }), 64);
  // Toward the middle: left on the right edge, up on the bottom.
  assert.equal(dragIcon(drag, { x: 54, y: 500 }, "right"), 44);
  assert.equal(dragIcon(drag, { x: 62, y: 492 }, "bottom"), 44);
});

test("wide is 240 on a side, and ignored on the bottom", () => {
  const v = { x: 0, y: 33, width: 1728, height: 1084 };
  assert.equal(railFrame(v, { wide: true }).width, EXPANDED);
  assert.equal(railFrame(v, { wide: true, side: "bottom" }).height, 62);
  assert.equal(sections(null, 40, "left", true)[0].props.width, EXPANDED);
  assert.equal(gap(40), 2);
});

test("auto-hide: out past the edge, back when the pointer touches it", () => {
  const v = { x: 0, y: 33, width: 1728, height: 1084 };
  const left = railFrame(v);
  assert.equal(hiddenFrame(left, v).x, -63);
  assert.equal(hiddenFrame(railFrame(v, { side: "right" }), v, "right").x, 1729);
  assert.equal(hiddenFrame(railFrame(v, { side: "bottom" }), v, "bottom").y, 1118);
  assert.equal(touchesEdge({ x: 0, y: 500 }, left, v), true);
  assert.equal(touchesEdge({ x: 30, y: 500 }, left, v), false);
  // Only along the rail: a short one isn't touched past its ends.
  const short = railFrame(v, { length: 300 });
  assert.equal(touchesEdge({ x: 0, y: 40 }, short, v), false);
  assert.equal(touchesEdge({ x: 1727, y: 500 }, railFrame(v, { side: "right" }), v, "right"), true);
  assert.equal(touchesEdge({ x: 900, y: 1116 }, railFrame(v, { side: "bottom" }), v, "bottom"), true);
  assert.equal(inside({ x: 10, y: 100 }, left), true);
  assert.equal(inside({ x: 100, y: 100 }, left), false);
});

test("a routed mod gets the icon's box and shape, as from the Rust Rail", () => {
  assert.deepEqual(routedProps(40, "com.apple.Music", "Music"), {
    place: "rail",
    size: "icon",
    width: 40,
    height: 40,
    icon: { size: 32, radius: 7, inset: 4 },
    app: "com.apple.Music",
    name: "Music",
  });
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

test("the rail holds spaces and apps, then the items at its end", () => {
  const frame = { x: 0, y: 33, width: 62, height: 1000 };
  const got = sections(frame, 40, "right");
  // Pinned apps, this space's, then the spaces, as the Rust Rail orders them.
  assert.deepEqual(got.map((c) => c.key), ["pinned", "line-pinned", "space", "line-spaces", "spaces"]);
  assert.deepEqual(got[0].props, { frame, width: 62, icon: 40, side: "right", wide: false, holds: "pinned" });
  assert.equal(got[2].grow, true);
  // Section sizes along the rail; unset (or nonsense) fits.
  const sized = sections(frame, 40, "left", false, { pinned: 120, spaces: "x" });
  assert.equal(sized[0].size, 120);
  assert.equal(sized[4].size, null);
  const ends = endItems(["trash", { nope: 1 }, "", "preferences"], frame, 40);
  assert.deepEqual(ends.map((c) => c.mod), ["trash", "preferences"]);
  assert.deepEqual(ends[0].props, { place: "rail", frame, icon: 40, side: "left", width: 62, height: 40 });
  assert.equal(endItems(["trash"], frame, 40, "bottom")[0].props.width, 40);
  assert.deepEqual(endItems(undefined, frame, 40), []);
});

test("the menu opens beside the icon, sized to its rows", () => {
  const icon = { x: 10, y: 100, width: 40, height: 40 };
  assert.deepEqual(menuFrame(icon, 3), { x: 56, y: 100, width: 180, height: 96 });
  assert.deepEqual(menuFrame(icon, 3, "right"), { x: -176, y: 100, width: 180, height: 96 });
  assert.deepEqual(menuFrame(icon, 3, "bottom"), { x: 10, y: -2, width: 180, height: 96 });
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

const SPACES = [
  { index: 0, is_active: false, windows: [{ bundle_id: "com.apple.Safari" }] },
  { index: 1, is_active: true, windows: [{ bundle_id: "com.microsoft.VSCode" }, { bundle_id: "com.apple.Music" }] },
];
const RUN = [
  { name: "Safari", bundle: "com.apple.Safari", helper: false },
  { name: "Code", bundle: "com.microsoft.VSCode", helper: false },
  { name: "Music", bundle: "com.apple.Music", helper: false },
  { name: "Slack", bundle: "com.tinyspeck.slackmacgap", helper: false },
  { name: "Notes", bundle: "com.apple.Notes", helper: false },
  { name: "Mail", bundle: "com.apple.mail", helper: false },
];

test("pinned: then running apps shown on all spaces", () => {
  const got = appsFor("pinned", RUN, ["com.apple.Music"], [], icon, { allSpaces: ["com.tinyspeck.slackmacgap", "com.not.running"] });
  assert.deepEqual(got.map((a) => a.bundle), ["com.apple.Music", "com.tinyspeck.slackmacgap"]);
});

test("space: pinned to it, windows here, windowless ones last used here", () => {
  const where = {
    spaces: SPACES,
    spaceApps: [[], ["com.apple.iCal"]],
    allSpaces: ["com.tinyspeck.slackmacgap"],
    lastSpaces: { "com.apple.Notes": 1, "com.apple.mail": 0 },
  };
  const got = appsFor("space", RUN, ["com.apple.Music"], [], icon, where);
  // Calendar (pinned here, not running), Code (a window here); Music is
  // pinned, Slack on all spaces, Safari's window is elsewhere, Mail was
  // last used on the other space.
  assert.deepEqual(got.map((a) => [a.bundle, a.running]), [
    ["com.apple.iCal", false],
    ["com.microsoft.VSCode", true],
    ["com.apple.Notes", true],
  ]);
});

test("Rift's room for the rail: on its edge, none when it's away", () => {
  const side = { x: 5, y: 38, width: 62, height: 1074 };
  assert.deepEqual(gapsFor(side), { left: 72, right: 0, bottom: 0 });
  assert.deepEqual(gapsFor(side, "right", 0), { left: 0, right: 62, bottom: 0 });
  assert.deepEqual(gapsFor({ x: 5, y: 1050, width: 1718, height: 62 }, "bottom"), { left: 0, right: 0, bottom: 72 });
  assert.deepEqual(gapsFor(side, "left", 5, true), { left: 0, right: 0, bottom: 0 });
});
