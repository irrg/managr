import { test } from "node:test";
import assert from "node:assert/strict";
import { appWindows, contentFor, keepsOpen, capped, popRect, isCurrent } from "../mods/popover/pop.js";
import { hintFor } from "../mods/popover/pop.js";
import { popFrame, badgeFor, dotPlace } from "../mods/apps/apps.js";

const win = (title, w, h, id = 1) => ({ title, bundle_id: "com.x", app_name: "X", window_server_id: id, frame: { size: { width: w, height: h } } });
const SPACES = [
  { index: 0, windows: [win("small", 100, 100, 1), { title: "other", bundle_id: "com.y" }] },
  { index: 1, windows: [win("big", 800, 600, 2)] },
];

test("an app's windows across spaces, with their space", () => {
  assert.deepEqual(appWindows("com.x", SPACES).map((w) => [w.title, w.space]), [["small", 0], ["big", 1]]);
});

test("a routed mod shows; no route lists the windows", () => {
  assert.deepEqual(contentFor("music", [], true, 0), { mod: "music" });
  assert.deepEqual(contentFor(null, ["w"], true, 0), { list: ["w"] });
});

test("the window preview gets the biggest window, or falls back to the list", () => {
  const ws = appWindows("com.x", SPACES);
  assert.deepEqual(contentFor("window", ws, true, 5).window, { id: 2, title: "big", app: "X", opened: 5 });
  assert.ok(contentFor("window", ws, false, 5).list);
  assert.ok(contentFor("window", [], true, 5).list);
});

test("the popover opens beside the icon", () => {
  const icon = { x: 10, y: 100, width: 40, height: 40 };
  // Beside a side rail, centered on the icon (its middle, 120).
  assert.deepEqual(popFrame(icon), { frame: { x: 60, y: 90, width: 300, height: 60 }, fit: "center" });
  assert.deepEqual(popFrame(icon, "right"), { frame: { x: -300, y: 90, width: 300, height: 60 }, fit: "center" });
  assert.deepEqual(popFrame(icon, "bottom"), { frame: { x: 2, y: 30, width: 300, height: 60 }, fit: "end" });
});

test("a fitted popover keeps its top, or its bottom when it grows up", () => {
  const at = { x: 0, y: 100, width: 300, height: 60 };
  assert.deepEqual(popRect(at, { width: 300, height: 200 }, "start"), { x: 0, y: 100, width: 300, height: 200 });
  assert.deepEqual(popRect(at, { width: 300, height: 200 }, "end"), { x: 0, y: -40, width: 300, height: 200 });
  // Centered on the row, then kept on the screen: near the bottom it's
  // pushed up, and it never starts above the top.
  assert.deepEqual(popRect(at, { width: 300, height: 200 }, "center"), { x: 0, y: 30, width: 300, height: 200 });
  const visible = { x: 0, y: 33, width: 1728, height: 1084 };
  const low = { x: 0, y: 1060, width: 300, height: 60 };
  assert.deepEqual(popRect(low, { width: 300, height: 400 }, "center", visible), { x: 0, y: 717, width: 300, height: 400 });
  assert.equal(popRect(at, { width: 300, height: 200 }, "center", visible).y, 33);
});

test("the pointer keeps it open over the icon, the popover, or the gap between", () => {
  const anchor = { x: 10, y: 100, width: 40, height: 40 };
  const pop = { x: 60, y: 92, width: 300, height: 200 };
  assert.ok(keepsOpen({ x: 20, y: 110 }, anchor, pop));
  assert.ok(keepsOpen({ x: 55, y: 110 }, anchor, pop));
  assert.ok(keepsOpen({ x: 200, y: 250 }, anchor, pop));
  assert.ok(!keepsOpen({ x: 20, y: 300 }, anchor, pop));
  assert.ok(!keepsOpen({ x: 500, y: 110 }, anchor, pop));
  // On the right: the popover to the icon's left.
  const left = { x: -310, y: 92, width: 300, height: 200 };
  assert.ok(keepsOpen({ x: -5, y: 110 }, anchor, left));
  assert.ok(!keepsOpen({ x: -5, y: 160 }, anchor, left));
  // On the bottom: the popover above the icon.
  const above = { x: 2, y: -110, width: 300, height: 200 };
  assert.ok(keepsOpen({ x: 20, y: 95 }, anchor, above));
  assert.ok(!keepsOpen({ x: 60, y: 95 }, { ...anchor }, { ...above, width: 30 }));
});

test("long lists are capped, with a count of the rest", () => {
  assert.deepEqual(capped([1, 2, 3], 2), { shown: [1, 2], more: 1 });
  assert.deepEqual(capped([1], 2), { shown: [1], more: 0 });
});

test("an app's badge: its signals first, urgent if any is high; none without", () => {
  const sigs = [{ app: "com.x", urgency: "normal" }, { app: "com.x", urgency: "high" }, { app: "com.y" }];
  assert.deepEqual(badgeFor("com.x", sigs), { text: "2", urgent: true });
  assert.deepEqual(badgeFor("com.y", sigs), { text: "1", urgent: false });
  assert.equal(badgeFor("com.z", sigs), null);
});

test("the running dot sits on the rail's outer edge", () => {
  // 6 pt in from a 62 pt rail's edge, the 40 pt icon 11 in: 5 outside it.
  assert.deepEqual(dotPlace("left"), { left: -5, top: 18 });
  assert.deepEqual(dotPlace("right"), { right: -5, top: 18 });
  assert.deepEqual(dotPlace("bottom"), { bottom: -5, left: 18 });
  // 32 pt: 5 in from a 50 pt rail, the icon 9 in.
  assert.deepEqual(dotPlace("left", 32), { left: -4, top: 14 });
});

test("the hint: tabs once read, else windows", () => {
  assert.equal(hintFor(null, 1), "1 window");
  assert.equal(hintFor(null, 3), "3 windows");
  assert.equal(hintFor([{}, {}], 3), "2 tabs");
});

import { agentHint, agentLook } from "../mods/popover/pop.js";
import { herdrBadge, initials, appsFor as appsFor2 } from "../mods/apps/apps.js";

test("Herdr: its hint, each agent's look, and its badge", () => {
  const list = [
    { is_agent: true, activity: "working" },
    { is_agent: true, activity: "blocked" },
    { is_agent: false, activity: "idle" },
  ];
  assert.equal(agentHint(list), "2 agents");
  assert.equal(agentHint([{ is_agent: false }]), "1 terminal");
  assert.deepEqual(agentLook(list[1]), { icon: "circle-alert", tone: "high" });
  assert.deepEqual(agentLook(list[2]), { icon: "terminal", tone: "plain" });
  assert.deepEqual(herdrBadge(list), { icon: "circle-alert", urgent: true });
  assert.deepEqual(herdrBadge([list[0]]), { icon: "loader", urgent: false });
  assert.equal(herdrBadge([list[2]]), null);
});

test("initials for an app with no icon", () => {
  assert.equal(initials("Visual Studio Code"), "VS");
  assert.equal(initials("com.example"), "CE");
  assert.equal(initials(""), "?");
});

test("tiles here are listed among this space's apps; Managr itself isn't", () => {
  const spaces = [{ index: 0, is_active: true, windows: [{ bundle_id: "dev.irrg.managr", title: "Managr · Desk", is_focused: true, id: { pid: 9, idx: 1 } }] }];
  const running = [{ name: "Managr", bundle: "dev.irrg.managr", helper: false }];
  const tileOf = (t) => (t === "Managr · Desk" ? { name: "desk", title: "Desk", icon: "layout" } : null);
  const got = appsFor2("space", running, [], [], (b) => b, { spaces, tileOf });
  assert.deepEqual(got.map((a) => [a.bundle, a.name, a.tile, a.active]), [["tile:desk", "Desk", true, true]]);
  assert.deepEqual(appsFor2("running", running, [], [], (b) => b), []);
});

test("the front window: the window server's when known, else the engine's focus", () => {
  assert.equal(isCurrent({ window_server_id: 7, is_focused: false }, 7), true);
  assert.equal(isCurrent({ window_server_id: 8, is_focused: true }, 7), false);
  assert.equal(isCurrent({ window_server_id: 8, is_focused: true }, null), true);
  assert.equal(isCurrent({ is_focused: false }, 7), false);
});

import { motionState, inMotion, motionTick } from "../mods/apps/apps.js";

test("apps grow in and shrink out as this space's change", () => {
  const app = (b) => ({ bundle: b });
  const st = motionState();
  const phases = (rows) => rows.map((r) => `${r.app.bundle}:${r.phase}`).join(" ");
  // The first time, nothing moves.
  assert.equal(phases(inMotion(st, [app("a"), app("b")], 0)), "a:open b:open");
  // Another space: b leaves from where it was, c enters closed.
  assert.equal(phases(inMotion(st, [app("a"), app("c")], 100)), "a:open b:leave c:enter");
  // The next frame opens c; b stays until it's done leaving.
  assert.equal(motionTick(st, 130), true);
  assert.equal(phases(inMotion(st, [app("a"), app("c")], 130)), "a:open b:leave c:open");
  assert.equal(motionTick(st, 300), true);
  assert.equal(phases(inMotion(st, [app("a"), app("c")], 300)), "a:open c:open");
  assert.equal(motionTick(st, 330), false);
  // Back before it finished leaving: just open again.
  inMotion(st, [app("a")], 400);
  assert.equal(phases(inMotion(st, [app("a"), app("c")], 420)), "a:open c:open");
});
