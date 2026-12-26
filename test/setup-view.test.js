// Setup's card in the harness: every step and state (components.md §6),
// Set Up Later, a rerun, the gear's way back, and the rail's side written.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount } from "./harness.js";
const { GUARD_MS } = await import("../app/ui/ui.js");
import { windowsCard, accessSteps, cardFrame, dockWrite, laterRecord, accessOf, startStep } from "../mods/setup/setup.js";
import { accessSkipped } from "../mods/preferences/access.js";

const ACCESS = { status: "denied", page: "System & App Protection Override", byHand: true, url: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility" };
const RAIL = { x: 5, y: 30, width: 62, height: 800, side: "left" };

function setup({ record = null, access = ACCESS, props = {}, rail = {}, dock = "bottom", frame = RAIL } = {}) {
  const state = { access: { ...access }, saved: [] };
  const m = mount("setup", {
    props,
    settings: { rail: { side: "right", ...rail } },
    shared: { "rail.frame": frame },
    fakes: {
      checking: () => false,
      setupState: () => record,
      windowAccess: () => state.access,
      dockEdge: () => dock,
      saveSetupState: (patch) => state.saved.push(patch),
      screens: () => [{ main: true, frame: { x: 0, y: 0, width: 1440, height: 900 }, visible: { x: 0, y: 25, width: 1440, height: 875 } }],
    },
  });
  return m.then(async (m) => {
    await m.advance(GUARD_MS);
    return Object.assign(m, { access: state.access, saved: state.saved });
  });
}

const has = (m, text) => m.render().text().includes(text);
const checks = (m, step) => m.render().find(`step-${step}`).findAll((e) => e.kind === "svg" && e.path === "icons/check.svg").length;

test("first launch: the rail starts at the Dock's edge, and picking an edge moves it at once", async () => {
  const m = await setup({ dock: "bottom" });
  assert.deepEqual(m.called("setSetting")[0], ["side", "bottom", "rail"]);
  assert.ok(has(m, "This is your rail") && has(m, "It starts with the apps from your Dock") && has(m, "Set Up Later"));
  // The chosen tile is the rail's edge.
  assert.equal(m.view.step, "rail");
  await m.fire("edge-left", "click");
  assert.equal(m.state.settings.rail.side, "left");
  assert.deepEqual(m.called("setSetting").at(-1), ["side", "left", "rail"]);
  // Picking the edge it's on writes nothing more.
  const n = m.called("setSetting").length;
  await m.fire("edge-left", "click");
  assert.equal(m.called("setSetting").length, n);
  m.unmount();
});

test("a first run left half done still starts at the Dock's edge", async () => {
  const m = await setup({ record: { first: true }, dock: "left" });
  assert.deepEqual(m.called("setSetting")[0], ["side", "left", "rail"]);
  m.unmount();
});

test("an install that has run setup never moves the rail by itself", async () => {
  for (const record of [{ done: true }, { later: true }, { first: true, later: true }]) {
    const m = await setup({ record, dock: "bottom" });
    assert.equal(m.called("setSetting").length, 0, JSON.stringify(record));
    m.unmount();
  }
});

test("the card sits beside the rail and follows it when it moves", async () => {
  const m = await setup();
  // Its size, once drawn.
  await m.fire("setup", "size_change", { width: 348, height: 300 });
  assert.deepEqual(m.called("setFrame").at(-1)[0], { x: 5 + 62 + 10, y: 30, width: 348, height: 300 });
  // The rail goes to the right: the card goes with it.
  m.state.shared["rail.frame"] = { x: 1373, y: 30, width: 62, height: 800, side: "right" };
  await m.advance(250);
  assert.deepEqual(m.called("setFrame").at(-1)[0], { x: 1373 - 10 - 348, y: 30, width: 348, height: 300 });
  // And to the bottom: above it, centred.
  m.state.shared["rail.frame"] = { x: 5, y: 833, width: 1430, height: 62, side: "bottom" };
  await m.advance(250);
  assert.deepEqual(m.called("setFrame").at(-1)[0], { x: Math.round(5 + (1430 - 348) / 2), y: 833 - 10 - 300, width: 348, height: 300 });
  m.unmount();
});

test("windows on 27.3: the three steps, then waiting, then allowed", async () => {
  const m = await setup();
  await m.fire("next", "click");
  assert.equal(checks(m, "rail"), 1);
  for (const part of ["Let Managr see your windows", "In System Settings", "Click +, then choose Managr", "Click Override System Protections", "Not Choose Apps", "Click OK on each, then Allow", "stern warning", "Not Now", "Open System Settings"]) {
    assert.ok(has(m, part), part);
  }
  await m.fireArmed("open-settings", "click");
  assert.equal(m.called("askWindowAccess").length, 1);
  assert.ok(has(m, "Waiting for macOS") && has(m, "Open Again"));
  assert.ok(has(m, "Click Override System Protections"), "the same steps while waiting");
  // Open Again opens it again.
  await m.fireArmed("open-again", "click");
  assert.equal(m.called("askWindowAccess").length, 2);
  // macOS says yes: within a second, without a click.
  m.access.status = "allowed";
  await m.advance(1000);
  assert.ok(has(m, "Managr can see your windows") && has(m, "Allowed") && has(m, "Live Activity"));
  assert.ok(!has(m, "Waiting for macOS"));
  await m.fire("next", "click");
  assert.equal(m.view.step, "dock");
  assert.equal(checks(m, "windows"), 1);
  m.unmount();
});

test("windows before 27.3: one step, the page by its name, no warning", async () => {
  const m = await setup({ access: { ...ACCESS, byHand: false, page: "Accessibility" }, props: { step: "windows" } });
  assert.ok(has(m, "Turn on Managr") && has(m, "Accessibility"));
  assert.ok(!has(m, "Click +") && !has(m, "stern warning"));
  m.unmount();
});

test("only some apps: how to remove Managr and add it again", async () => {
  const m = await setup({ access: { ...ACCESS, status: "partial" }, props: { step: "windows" } });
  for (const part of ["Managr can only see some apps", "Choose Apps", "Remove Managr from the list", "Select it, then click –", "Add it again", "This time, click Override System Protections", "Always"]) {
    assert.ok(has(m, part), part);
  }
  await m.fireArmed("open-settings", "click");
  assert.ok(has(m, "Waiting for macOS") && has(m, "Remove Managr from the list"));
  m.unmount();
});

test("Not Now skips window access and goes on to the Dock", async () => {
  const m = await setup({ props: { step: "windows" } });
  await m.fire("not-now", "click");
  assert.deepEqual(m.saved, [{ windows: "skipped" }]);
  assert.equal(m.view.step, "dock");
  assert.equal(checks(m, "windows"), 0, "skipped isn't done");
  m.unmount();
});

test("the Dock: Keep is the default, and only Finish hides it", async () => {
  const m = await setup({ props: { step: "dock" } });
  assert.ok(has(m, "Keep the Dock?") && has(m, "Keep the Dock") && has(m, "Hide the Dock"));
  assert.equal(m.view.dock, "keep");
  await m.fire("dock-hide", "click");
  assert.equal(m.state.settings.rail.hide_dock, undefined, "picking doesn't hide it");
  await m.fireArmed("finish", "click");
  assert.equal(m.state.settings.rail.hide_dock, true);
  assert.deepEqual(m.saved.at(-1), { done: true, later: false });
  assert.equal(m.view.step, "finished");
  m.unmount();
  // Keep writes nothing when the Dock shows already.
  const k = await setup({ props: { step: "dock" } });
  await k.fireArmed("finish", "click");
  assert.equal(k.called("setSetting").filter((a) => a[0] === "hide_dock").length, 0);
  k.unmount();
});

test("Finished: the three notes, Write a Mod with AI…, Done for good", async () => {
  const m = await setup({ props: { step: "finished" } });
  for (const part of ["You're set", "Red means it wants you", "Make the rail yours", "Change anything in Preferences", "Write a Mod with AI…", "Done"]) {
    assert.ok(has(m, part), part);
  }
  assert.equal(m.render().find("step-rail"), null, "no step bar");
  await m.fire("write-mod", "click");
  assert.deepEqual(m.called("openPreferences"), [["ai"]]);
  await m.fire("done", "click");
  assert.deepEqual(m.saved.at(-1), { done: true, later: false });
  assert.equal(m.called("closeWindow").length, 1);
  m.unmount();
});

test("Set Up Later closes, keeps the rail's edge, leaves the Dock alone", async () => {
  const m = await setup({ props: { step: "dock" } });
  await m.fire("dock-hide", "click");
  await m.fire("set-up-later", "click");
  assert.deepEqual(m.saved, [{ later: true, windows: "skipped" }]);
  assert.equal(m.called("closeWindow").length, 1);
  assert.equal(m.state.settings.rail.hide_dock, undefined);
  assert.equal(m.state.settings.rail.side, "bottom", "the edge chosen so far stays");
  m.unmount();
  // With window access allowed, nothing counts as skipped.
  const a = await setup({ access: { ...ACCESS, status: "allowed" } });
  await a.fire("set-up-later", "click");
  assert.deepEqual(a.saved, [{ later: true, windows: null }]);
  a.unmount();
});

test("a rerun shows every step done and clickable, with Done", async () => {
  const m = await setup({ record: { done: true }, access: { ...ACCESS, status: "allowed" }, rail: { side: "left" } });
  for (const s of ["rail", "windows", "dock"]) assert.equal(checks(m, s), 1, s);
  assert.ok(has(m, "Where should it go?") && !has(m, "It starts with the apps"));
  assert.ok(has(m, "Next: Windows") && has(m, "Done"));
  await m.fire("step-dock", "click");
  assert.equal(m.view.step, "dock");
  await m.fire("step-windows", "click");
  assert.ok(has(m, "Managr can see your windows"));
  await m.fire("done", "click");
  assert.equal(m.called("closeWindow").length, 1);
  m.unmount();
});

test("from the gear while skipped: the quiet card, then Allow… shows the steps", async () => {
  const m = await setup({ record: { later: true, windows: "skipped" }, props: { step: "windows" } });
  assert.ok(has(m, "Windows and badges are off") && has(m, "Your apps still open from the rail"));
  assert.equal(m.render().find("step-rail"), null, "no step bar");
  await m.fireArmed("allow-again", "click");
  assert.ok(has(m, "Let Managr see your windows") && has(m, "Set Up Later"));
  // Allowed later: the skip is cleared, so the gear's dot goes.
  await m.fireArmed("open-settings", "click");
  m.access.status = "allowed";
  await m.advance(1000);
  assert.deepEqual(m.saved.at(-1), { windows: null });
  m.unmount();
});

test("the gear's quiet dot: skipped and still not allowed", async () => {
  assert.equal(accessSkipped({ windows: "skipped" }, { status: "denied" }), true);
  assert.equal(accessSkipped({ windows: "skipped" }, { status: "partial" }), true);
  assert.equal(accessSkipped({ windows: "skipped" }, { status: "allowed" }), false);
  assert.equal(accessSkipped({ done: true }, { status: "denied" }), false);
  assert.equal(accessSkipped(null, null), false);
  const gear = (record) =>
    mount("preferences", {
      props: { place: "rail", width: 40, height: 40 },
      fakes: { setupState: () => record, windowAccess: () => ({ status: "denied" }), tiles: () => [] },
    });
  const m = await gear({ windows: "skipped" });
  const dots = m.render().findAll((e) => e.style?.("bg") === m.fake.theme().quiet);
  assert.equal(dots.length, 1, "a quiet dot");
  assert.equal(m.render().findAll((e) => e.style?.("bg") === m.fake.theme().alert).length, 0, "never an alert");
  m.unmount();
  // Its card leads back to setup's Windows step.
  const card = await mount("preferences", { props: { place: "popover" }, fakes: { setupState: () => ({ windows: "skipped" }), windowAccess: () => ({ status: "denied" }), tiles: () => [] } });
  await card.fire("setup-windows", "click");
  assert.deepEqual(card.called("openSetup"), [["windows"]]);
  card.unmount();
  const none = await gear({ done: true });
  assert.equal(none.render().findAll((e) => e.style?.("bg") === none.fake.theme().quiet).length, 0);
  none.unmount();
});

test("setup's pure parts", () => {
  assert.deepEqual(windowsCard("allowed", { waiting: true, skipped: true }), { kind: "allowed", waiting: false });
  assert.deepEqual(windowsCard("denied", { skipped: true }), { kind: "skipped", waiting: false });
  assert.deepEqual(windowsCard("partial", { waiting: true }), { kind: "partial", waiting: true });
  assert.deepEqual(windowsCard("denied"), { kind: "needed", waiting: false });
  assert.equal(accessSteps(accessOf(ACCESS), "needed").length, 3);
  assert.equal(accessSteps(accessOf({ ...ACCESS, byHand: false }), "needed").length, 1);
  assert.equal(accessSteps(accessOf(ACCESS), "partial").length, 2);
  assert.equal(accessOf(null).status, "denied");
  assert.equal(accessOf({ status: "weird" }).status, "denied");
  assert.equal(startStep("nope"), "rail");
  assert.equal(startStep("finished"), "finished");
  assert.equal(dockWrite("hide", false), true);
  assert.equal(dockWrite("hide", true), undefined);
  assert.equal(dockWrite("keep", true), null);
  assert.equal(dockWrite("keep", false), undefined);
  assert.deepEqual(laterRecord("partial"), { later: true, windows: "skipped" });
  // Kept on the screen.
  const screen = { x: 0, y: 25, width: 1440, height: 875 };
  assert.deepEqual(cardFrame({ x: 5, y: 860, width: 62, height: 30, side: "left" }, { width: 348, height: 300 }, 10, screen), { x: 77, y: 600, width: 348, height: 300 });
  assert.equal(cardFrame(null, { width: 1, height: 1 }, 10), null);
});
