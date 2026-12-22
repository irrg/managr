import { test } from "node:test";
import assert from "node:assert/strict";
import { railFrame, resized, outwardBy, draggedLength, sectionSize, snapIcon, thickness, withAlpha, sections, endItems, hiddenFrame, touchesEdge, inside, gap, gapsFor, slideFrame, slideStep, roomFor, padded, wholeIconsTrim, glyphSize, EXPANDED, widePinned, MIN_APP_ROWS } from "../mods/rail/rail.js";
import { appsFor, hereFrom, menuFrame, routedProps, clickPlan } from "../mods/apps/apps.js";
import { current } from "../mods/spaces/current.js";
import { menuItems, menuEffect, outside, menuRect } from "../mods/app-menu/menu.js";

test("the frame follows the rail's settings", () => {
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

test("the inner edge: icons a step at a time, then wide, and back", () => {
  assert.deepEqual(resized(40, 8, false, true), { size: 44 });
  assert.deepEqual(resized(40, -100, false, true), { size: 32 });
  // Past the largest size by 40: wide (sides only).
  assert.deepEqual(resized(40, 99 - 62 + 41, false, true), { wide: true });
  assert.deepEqual(resized(40, 200, false, false), { size: 64 });
  // Wide: narrow once dragged 40 back in.
  assert.equal(resized(40, -30, true, true), null);
  assert.deepEqual(resized(40, -41, true, true), { wide: false });
  assert.equal(outwardBy({ x: 62, y: 0 }, { x: 54, y: 0 }, "right"), 8);
  assert.equal(outwardBy({ x: 0, y: 500 }, { x: 0, y: 492 }, "bottom"), 8);
});

test("the ends: the length from the free end, in whole icons", () => {
  // At the start (the top): only the end moves it.
  assert.equal(draggedLength("start", false, 100, 38, 600, 1074, 42), undefined);
  assert.equal(draggedLength("start", true, 38 + 650, 38, 600, 1074, 42), 642);
  // At the end: only the start.
  assert.equal(draggedLength("end", true, 900, 38, 600, 1074, 42), undefined);
  assert.equal(draggedLength("end", false, 100, 474, 600, 1074, 42), 978);
  // Centered: both ends, twice as far.
  assert.equal(draggedLength("center", true, 38 + 300 + 321, 38, 600, 1074, 42), 642);
  // To the edge: it fills it; never under 160.
  assert.equal(draggedLength("start", true, 2000, 38, 600, 1074, 42), null);
  assert.equal(draggedLength("start", true, 40, 38, 600, 1074, 42), 160);
});

test("section lines: pinned grow as theirs moves on, spaces as theirs moves back", () => {
  // Whole icons: 42 apart, 2 between (n take 42n − 2).
  assert.equal(sectionSize(true, 300, 200, 260, 42, 420, 2), 166);
  assert.equal(sectionSize(false, 800, 200, 760, 42, 420, 2), 250);
  // At least a row; all of them fits again.
  assert.equal(sectionSize(true, 300, 200, 0, 42, 420, 2), 40);
  assert.equal(sectionSize(true, 300, 200, 600, 42, 420, 2), null);
});

test("wide is 240 on a side, and ignored on the bottom", () => {
  const v = { x: 0, y: 33, width: 1728, height: 1084 };
  assert.equal(railFrame(v, { wide: true }).width, EXPANDED);
  assert.equal(railFrame(v, { wide: true, side: "bottom" }).height, 62);
  assert.equal(sections(null, 40, "left", true)[0].props.width, EXPANDED);
  assert.equal(gap(40), 2);
});

test("wide, the rail takes its whole edge whatever its length and position", () => {
  const v = { x: 0, y: 33, width: 1728, height: 1084 };
  const full = { x: 5, y: 38, width: EXPANDED, height: 1074 };
  assert.deepEqual(railFrame(v, { wide: true }), full);
  assert.deepEqual(railFrame(v, { wide: true, length: 400, position: "end", trim: 30 }), full);
  assert.equal(railFrame(v, { wide: true, side: "right", length: 400, position: "start" }).height, 1074);
  // The bottom keeps its length (wide doesn't apply there).
  assert.equal(railFrame(v, { wide: true, side: "bottom", length: 600 }).width, 600);
});

test("wide, pinned apps show whole unless this space's apps would lose their rows", () => {
  // 42 apart, 2 between: 5 pinned are 208, 3 rows of apps 124.
  assert.equal(MIN_APP_ROWS, 3);
  assert.equal(widePinned(208, null, 600, 42, 2), null);
  assert.equal(widePinned(208, 80, 332, 42, 2), null);
  // Not measured yet: whole.
  assert.equal(widePinned(208, 80, 0, 42, 2), null);
  // Too little room: pinned_size, if it leaves the apps their rows.
  assert.equal(widePinned(208, 82, 300, 42, 2), 82);
  // Unset, or too big: as many whole rows as leave them (176 → 4 rows, 166).
  assert.equal(widePinned(208, null, 300, 42, 2), 166);
  assert.equal(widePinned(208, 500, 300, 42, 2), 166);
  // At least one row.
  assert.equal(widePinned(208, null, 100, 42, 2), 40);
});

test("auto-hide: out past the edge, back when the pointer touches it", () => {
  const v = { x: 0, y: 33, width: 1728, height: 1084 };
  const left = railFrame(v);
  assert.equal(hiddenFrame(left, v).x, -87);
  assert.equal(hiddenFrame(railFrame(v, { side: "right" }), v, "right").x, 1753);
  assert.equal(hiddenFrame(railFrame(v, { side: "bottom" }), v, "bottom").y, 1142);
  assert.equal(touchesEdge({ x: 0, y: 500 }, left, v), true);
  assert.equal(touchesEdge({ x: 30, y: 500 }, left, v), false);
  assert.equal(touchesEdge({ x: 3, y: 500 }, left, v), true);
  // It slides a quarter of the whole way each check, landing exactly.
  assert.equal(slideStep(0, 1), 0.25);
  assert.equal(slideStep(0.99, 1), 1);
  // All the way in four checks, either way.
  let r = 0;
  for (let i = 0; i < 4; i++) r = slideStep(r, 1);
  assert.equal(r, 1);
  assert.equal(slideStep(slideStep(slideStep(slideStep(1, 0), 0), 0), 0), 0);
  assert.deepEqual(slideFrame({ x: -63, y: 38, width: 62, height: 10 }, { x: 5, y: 38, width: 62, height: 10 }, 0.5), { x: -29, y: 38, width: 62, height: 10 });
  // Only along the rail: a short one isn't touched past its ends.
  const short = railFrame(v, { length: 300 });
  assert.equal(touchesEdge({ x: 0, y: 40 }, short, v), false);
  assert.equal(touchesEdge({ x: 1727, y: 500 }, railFrame(v, { side: "right" }), v, "right"), true);
  assert.equal(touchesEdge({ x: 900, y: 1116 }, railFrame(v, { side: "bottom" }), v, "bottom"), true);
  assert.equal(inside({ x: 10, y: 100 }, left), true);
  assert.equal(inside({ x: 100, y: 100 }, left), false);
});

test("a routed mod gets the icon's box and shape", () => {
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
  // Pinned apps, this space's, then the spaces.
  assert.deepEqual(got.map((c) => c.key), ["pinned", "line-pinned", "space", "line-spaces", "spaces"]);
  assert.deepEqual(got[0].props, { frame, rail: frame, width: 62, icon: 40, side: "right", wide: false, holds: "pinned" });
  assert.equal(got[2].grow, true);
  // Section sizes along the rail; unset (or nonsense) fits.
  const sized = sections(frame, 40, "left", false, { pinned: 120, spaces: "x" });
  assert.equal(sized[0].size, 120);
  // The spaces always show whole: no size.
  assert.equal(sized[4].size, undefined);
  assert.equal(sized[4].clips, true);
  const ends = endItems(["trash", { nope: 1 }, "", "preferences"], frame, 40);
  assert.deepEqual(ends.map((c) => c.mod), ["trash", "preferences"]);
  assert.deepEqual(ends[0].props, {
    place: "rail",
    size: "icon",
    width: 40,
    height: 40,
    icon: { size: 32, radius: 7, inset: 4 },
    frame,
    side: "left",
  });
  // The same box and shape a routed mod gets.
  const routed = routedProps(40, "x", "x");
  assert.deepEqual(ends[0].props.icon, routed.icon);
  assert.equal(endItems(["trash"], frame, 40, "bottom")[0].props.width, 40);
  assert.deepEqual(endItems(undefined, frame, 40), []);
});

test("the menu opens beside the icon, growing away from the rail's end", () => {
  const icon = { x: 10, y: 100, width: 40, height: 40 };
  assert.deepEqual(menuFrame(icon), { frame: { x: 56, y: 100, width: 220, height: 40 }, fit: "start" });
  assert.equal(menuFrame(icon, "right").frame.x, -216);
  assert.deepEqual(menuFrame(icon, "bottom"), { frame: { x: 10, y: 54, width: 220, height: 40 }, fit: "end" });
  assert.equal(menuRect({ x: 10, y: 54, width: 220, height: 40 }, { width: 220, height: 200 }, "end").y, -106);
  // Near the screen's bottom, it slides up to fit.
  const visible = { x: 0, y: 33, width: 1728, height: 1084 };
  assert.equal(menuRect({ x: 10, y: 1050, width: 220, height: 40 }, { width: 220, height: 300 }, "start", visible).y, 817);
});

// The spaces provider's spaces (spaces.current's `spaces`).
const MENU_SPACES = [
  { index: 0, name: "S0", active: true, windows: [{ id: 11, pid: 1, title: "Inbox", bundle: "com.fastmail" }] },
  { index: 1, name: "S1", active: false, windows: [{ id: 12, pid: 1, title: "", bundle: "com.fastmail" }] },
];
const DEFS = [{ name: "Home", icon: "house" }, { name: "Code", icon: "code", apps: ["com.microsoft.VSCode"] }];

test("menu: windows, then what you can do", () => {
  const items = menuItems({ bundle: "com.fastmail", name: "Fastmail", running: true }, { spaces: MENU_SPACES, defs: DEFS });
  assert.deepEqual(
    items.map((i) => [i.title, i.detail ?? null]),
    [["Inbox", null], ["Untitled", "Code"], ["Pin Application", null], ["Show on All Spaces", null], ["Move to Code", null], ["Show in Finder", null], ["Hide", null], ["Quit", null]],
  );
  // Not running: Open, no Hide or Quit; pinned to Code: Unpin, no move there.
  const off = menuItems({ bundle: "com.microsoft.VSCode", name: "Code", running: false }, { spaces: MENU_SPACES, defs: DEFS, tile: "x" });
  assert.deepEqual(off.map((i) => i.title), ["Open Code", "Unpin Application", "Show on All Spaces", "Show as Tile", "Show in Finder"]);
  // On all spaces: checked.
  assert.equal(menuItems({ bundle: "a", running: true }, { spaces: MENU_SPACES, allSpaces: ["a"] }).find((i) => i.id === "all-spaces").checked, true);
});

test("menu: pin, unpin, all spaces and move", () => {
  const state = { spaces: MENU_SPACES, defs: DEFS, pinned: ["p"], allSpaces: ["e"] };
  // Pin: to this space, its windows elsewhere moved here.
  const pin = menuEffect("pin", "com.fastmail", state, 0);
  assert.deepEqual(pin.set.spaces[0].apps, ["com.fastmail"]);
  assert.deepEqual(pin.moves, [{ id: 12, to: 0 }]);
  // Pin one shown on all spaces: pinned everywhere.
  assert.deepEqual(menuEffect("pin", "e", state, 0).set, { all_spaces: [], pinned: ["p", "e"] });
  // Unpin one pinned everywhere: still shown on all spaces.
  assert.deepEqual(menuEffect("unpin", "p", state, 0).set, { pinned: [], all_spaces: ["e", "p"] });
  // Unpin one pinned to a space.
  assert.deepEqual(menuEffect("unpin", "com.microsoft.VSCode", state, 0).set.spaces[1].apps, []);
  // All spaces on: pinned to a space becomes pinned everywhere.
  assert.deepEqual(menuEffect("all-spaces", "com.microsoft.VSCode", state, 0).set.pinned, ["p", "com.microsoft.VSCode"]);
  // Off for one pinned everywhere: pinned to this space instead.
  const off = menuEffect("all-spaces", "p", state, 1);
  assert.deepEqual(off.set.pinned, []);
  assert.deepEqual(off.set.spaces[1].apps, ["com.microsoft.VSCode", "p"]);
  // Move: pinned there, other settings kept.
  const move = menuEffect("move:1", "com.fastmail", state, 0);
  assert.deepEqual(move.set.spaces[1], { name: "Code", icon: "code", apps: ["com.microsoft.VSCode", "com.fastmail"] });
  assert.deepEqual(move.moves, [{ id: 11, to: 1 }]);
});

test("a click: the window here, else bring or switch, else open", () => {
  assert.deepEqual(clickPlan("com.fastmail", MENU_SPACES), { focus: 11 });
  const away = [{ ...MENU_SPACES[0], windows: [] }, MENU_SPACES[1]];
  assert.deepEqual(clickPlan("com.fastmail", away), { focus: 12, switchTo: 1 });
  assert.deepEqual(clickPlan("com.fastmail", away, true), { bring: 12, to: 0 });
  assert.deepEqual(clickPlan("com.other", MENU_SPACES), { open: "com.other" });
});

test("menu without spaces: no space items, and pinning is the rail's", () => {
  const items = menuItems({ bundle: "com.fastmail", name: "Fastmail", running: true }, { defs: DEFS, allSpaces: ["com.fastmail"], windows: [{ id: 5, bundle: "com.fastmail", title: "Inbox" }] });
  assert.deepEqual(items.map((i) => [i.title, i.detail ?? null]), [["Inbox", null], ["Pin Application", null], ["Show in Finder", null], ["Hide", null], ["Quit", null]]);
  // An app pinned to a space isn't pinned without spaces.
  assert.equal(menuItems({ bundle: "com.microsoft.VSCode", name: "Code", running: true }, { defs: DEFS }).find((i) => i.id.endsWith("pin")).id, "pin");
  for (const i of items) assert.doesNotMatch(`${i.title} ${i.detail ?? ""}`, /space/i);
  const state = { defs: DEFS, pinned: ["p"], allSpaces: ["e"] };
  assert.deepEqual(menuEffect("pin", "com.fastmail", state, 0), { set: { pinned: ["p", "com.fastmail"] }, moves: [] });
  assert.deepEqual(menuEffect("unpin", "p", state, 0), { set: { pinned: [] }, moves: [] });
  assert.deepEqual(menuEffect("move:1", "p", state, 0), { set: {}, moves: [] });
});

test("a press outside the menu is outside", () => {
  const f = { x: 56, y: 100, width: 180, height: 96 };
  assert.equal(outside(f, { x: 60, y: 120 }), false);
  assert.equal(outside(f, { x: 20, y: 120 }), true);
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
    // The spaces mod's provider, from the window engine's spaces.
    here: hereFrom(current(SPACES, 1000), [], 1000),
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

import { draggedOut, dropSlot, inserted, reordered, sortByOrder } from "../mods/apps/apps.js";

test("dragging apps: out past the inner edge, the nearest gap", () => {
  const f = { x: 5, y: 38, width: 62, height: 1000 };
  assert.equal(draggedOut(f, "left", { x: 90, y: 100 }), false);
  assert.equal(draggedOut(f, "left", { x: 92, y: 100 }), true);
  assert.equal(draggedOut({ ...f, x: 1600 }, "right", { x: 1575, y: 100 }), true);
  assert.equal(draggedOut({ x: 0, y: 1000, width: 900, height: 62 }, "bottom", { x: 100, y: 970 }), true);
  assert.equal(dropSlot(0, 42, 3), 0);
  assert.equal(dropSlot(64, 42, 3), 2);
  assert.equal(dropSlot(900, 42, 3), 3);
});

test("dropping apps: pinned at the gap, this space's order saved", () => {
  assert.deepEqual(inserted(["a", "b", "c"], "c", 0), ["c", "a", "b"]);
  assert.deepEqual(inserted(["a", "b"], "x", 9), ["a", "b", "x"]);
  // Shown here: a b c (d is saved, from another space).
  assert.deepEqual(reordered(["a", "b", "d"], ["a", "b", "c"], "c", 0), ["c", "a", "b", "d"]);
  const apps = [{ bundle: "new" }, { bundle: "b" }, { bundle: "a" }, { bundle: "other" }];
  assert.deepEqual(sortByOrder(apps, ["a", "b"]).map((a) => a.bundle), ["a", "b", "new", "other"]);
});

test("the window has room for the rail's shadow, only the margin toward the edge", () => {
  assert.deepEqual(roomFor("left", 5), { top: 24, right: 24, bottom: 24, left: 5 });
  assert.deepEqual(roomFor("right", 0), { top: 24, right: 0, bottom: 24, left: 24 });
  assert.deepEqual(roomFor("bottom", 40), { top: 24, right: 24, bottom: 24, left: 24 });
  assert.deepEqual(padded({ x: 5, y: 40, width: 62, height: 600 }, roomFor("left", 5)), { x: 0, y: 16, width: 91, height: 648 });
});

test("overflowing apps end on a whole icon", () => {
  // 42 apart, 2 between: 7 whole rows take 292 of 300, so 8 comes off,
  // whether or not the space has that many apps.
  assert.equal(wholeIconsTrim(300, 42, 2), 8);
  // Already whole: nothing.
  assert.equal(wholeIconsTrim(292, 42, 2), 0);
  // The rail is that much shorter, still where its position puts it.
  const v = { x: 0, y: 33, width: 1728, height: 1084 };
  const full = railFrame(v, { margin: 5 });
  const cut = railFrame(v, { margin: 5, trim: 8 });
  assert.equal(cut.height, full.height - 8);
  assert.equal(cut.y, full.y + 4);
});

test("spaces and end items stop growing at the standard size, except wide", () => {
  assert.equal(glyphSize(56), 40);
  assert.equal(glyphSize(32), 32);
  assert.equal(glyphSize(56, true), 56);
  const frame = { x: 0, y: 33, width: 87, height: 1000 };
  assert.equal(sections(frame, 56, "left").find((c) => c.key === "spaces").props.icon, 40);
  assert.equal(sections(frame, 56, "left").find((c) => c.key === "space").props.icon, 56);
});

test("whole-icon trim: edge cases and settling", () => {
  // An exact multiple of the pitch (less the last gap): nothing.
  assert.equal(wholeIconsTrim(42 * 5 - 2, 42, 2), 0);
  // Room for less than one icon: all of it (and the gap) comes off.
  assert.equal(wholeIconsTrim(30, 42, 2), 32);
  // Fed back what it measures, it settles within two steps, fractional
  // lengths too (one ending in .5 once never settled).
  for (let len = 50; len <= 1200; len += 0.25) {
    let room = len;
    let steps = 0;
    while (wholeIconsTrim(room, 42, 2) !== 0) {
      room -= wholeIconsTrim(room, 42, 2);
      assert.ok(++steps <= 2, `${len} doesn't settle`);
    }
  }
});

import { twoFit, smallLayout, inPairs, SMALL_ICONS } from "../mods/rail/rail.js";
import { inPairs as spacePairs } from "../mods/spaces/layout.js";

test("two small icons fit across the rail from icon size 56, never wide", () => {
  assert.deepEqual([32, 40, 48, 52, 56, 60, 64].map((i) => twoFit(i)), [false, false, false, false, true, true, true]);
  assert.equal(twoFit(64, true, "left"), false);
  // The bottom has no wide rail.
  assert.equal(twoFit(64, true, "bottom"), true);
});

test("small_icons falls back to a row when two don't fit or storeys would be the spaces alone", () => {
  assert.deepEqual(SMALL_ICONS, ["row", "wrap", "storeys"]);
  assert.equal(smallLayout("wrap", 64, false, "bottom"), "wrap");
  assert.equal(smallLayout("storeys", 56, false, "left"), "storeys");
  assert.equal(smallLayout("storeys", 48, false, "bottom"), "row");
  assert.equal(smallLayout("wrap", 64, true, "right"), "row");
  assert.equal(smallLayout("storeys", 64, false, "bottom", 0), "row");
  assert.equal(smallLayout("bogus", 64), "row");
  assert.equal(smallLayout(undefined, 64), "row");
});

test("wrapped small icons go in twos, in order", () => {
  assert.deepEqual(inPairs([1, 2, 3, 4, 5]), [[1, 2], [3, 4], [5]]);
  assert.deepEqual(inPairs([]), []);
  assert.deepEqual(spacePairs([1, 2, 3]), inPairs([1, 2, 3]));
});

test("the spaces section is told the small icons' layout", () => {
  const frame = { x: 0, y: 0, width: 99, height: 600 };
  assert.equal(sections(frame, 64, "bottom", false, {}, frame, "wrap").find((c) => c.key === "spaces").props.small, "wrap");
  assert.equal(sections(frame, 40, "left").find((c) => c.key === "spaces").props.small, "row");
});

import { switchedOn } from "../mods/rail/rail.js";

test("with the spaces mod switched off, no spaces and no line before them", () => {
  const frame = { x: 0, y: 0, width: 62, height: 600 };
  const keys = (on) => sections(frame, 40, "left", false, {}, frame, "row", on).map((c) => c.key);
  assert.deepEqual(keys(true), ["pinned", "line-pinned", "space", "line-spaces", "spaces"]);
  assert.deepEqual(keys(false), ["pinned", "line-pinned", "space"]);
  // This space's apps still take what's left.
  assert.equal(sections(frame, 40, "left", false, {}, frame, "row", false).at(-1).grow, true);
});

test("storeys need the spaces too; wrap folds the items alone", () => {
  assert.equal(smallLayout("storeys", 64, false, "left", 2, false), "row");
  assert.equal(smallLayout("storeys", 64, false, "left", 2, true), "storeys");
  assert.equal(smallLayout("wrap", 64, false, "left", 2, false), "wrap");
});

test("switchedOn: the spaces provider and the items whose mods are on", () => {
  const off = new Set(["trash"]);
  assert.deepEqual(switchedOn(["trash", "preferences", "", 3], (n) => !off.has(n)), { spaces: null, items: ["preferences"] });
  assert.deepEqual(switchedOn(["trash"], () => true, "spaces"), { spaces: "spaces", items: ["trash"] });
  // An answer that isn't false (an older host) counts as on.
  assert.deepEqual(switchedOn(["trash"], () => undefined, "spaces"), { spaces: "spaces", items: ["trash"] });
  assert.deepEqual(switchedOn(null, () => true), { spaces: null, items: [] });
  // A provider whose mod reads as off: no spaces.
  assert.equal(switchedOn([], () => false, "spaces").spaces, null);
});

test("the provider's mod is the one drawn in the spaces' place", () => {
  const frame = { x: 0, y: 0, width: 62, height: 600 };
  assert.equal(sections(frame, 40, "left", false, {}, frame, "row", "aerospace").at(-1).mod, "aerospace");
  assert.equal(sections(frame, 40, "left", false, {}, frame, "row", null).at(-1).key, "space");
});
