// Preferences › Permissions: window access for the rail (allowed, only
// some apps, not allowed: setup's Windows step asks), the optional ones
// with why and who uses them, the helpers of mods you added, and Reset…:
// asked first, a second click to act, then window access asked again.
// resetPermissions is always a fake here: nothing touches macOS.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";
const { GUARD_MS } = await import("../app/ui/ui.js");

const t = defaultTheme();
const p = (key, title, status, mods = [], extra = {}) => ({ key, title, why: `${title} why.`, ifNot: "", status, label: "", settingsUrl: `x-apple.systempreferences:${key}`, needsRelaunch: false, mods, ...extra });

function perms({ access = "allowed", helpers = [], unused = [], relaunch = false } = {}) {
  return {
    managr: [
      p("accessibility", "Window access", access),
      p("calendar", "Calendars", "allowed", [{ title: "Calendar" }], { needsRelaunch: relaunch }),
      p("automation:com.apple.finder", "Control Finder", "unknown", [{ title: "Trash" }]),
      p("location", "Location", "denied", [{ title: "Wi-Fi" }]),
      p("screenRecording", "Screen Recording", "not_asked", [{ title: "Window preview" }]),
    ],
    helpers,
    unused,
  };
}

async function open(opts = {}, reset = () => null) {
  const m = await mount("managr-preferences", {
    props: { page: "permissions" },
    fakes: {
      modList: () => [],
      modSettings: () => "{}",
      settingsChanged: () => 0,
      permissions: async () => perms(opts),
      windowAccess: () => ({ status: opts.access ?? "allowed", page: "System & App Protection Override", byHand: true, url: "x" }),
      // A fake: the real one runs tccutil, which this never does.
      resetPermissions: reset,
    },
  });
  await m.settle();
  await m.advance(GUARD_MS);
  return m;
}

test("for the rail: window access, with the page's name on this macOS; then the optional ones, each with who uses it", async () => {
  const m = await open();
  const text = m.render().text();
  assert.ok(text.indexOf("For the rail") < text.indexOf("Window access"));
  assert.ok(text.indexOf("Window access") < text.indexOf("Optional, for mods"));
  assert.match(text, /macOS calls this System & App Protection Override\./);
  assert.match(text, /Calendars why\. Used by Calendar\./);
  assert.match(text, /Control Finder why\. Used by Trash\./);
  // Allowed: a check in t.done; asked where it's used: "When needed";
  // denied: Open Settings…, its page.
  assert.ok(m.render().find(/^When needed$/));
  await m.fire("perm-location-settings", "click");
  assert.deepEqual(m.called("openSystemSettings"), [["x-apple.systempreferences:location"]]);
  assert.equal(m.render().find(/^Allowed$/).style("text_color"), t.done);
  m.unmount();
});

test("window access not allowed: Allow opens setup's Windows step; only some apps: Fix…, in the warning colour", async () => {
  let m = await open({ access: "denied" });
  await m.fireArmed("perm-accessibility-allow", "click");
  assert.deepEqual(m.called("openSetup"), [["windows"]]);
  m.unmount();
  m = await open({ access: "partial" });
  const only = m.render().find(/^Only some apps$/);
  assert.equal(only.style("text_color"), t.warning);
  await m.fireArmed("perm-accessibility-fix", "click");
  assert.deepEqual(m.called("openSetup"), [["windows"]]);
  m.unmount();
});

test("a permission allowed since Managr started offers a relaunch", async () => {
  const m = await open({ relaunch: true });
  await m.fire("relaunch", "click");
  assert.equal(m.called("relaunchManagr").length, 1);
  m.unmount();
});

test("mods you added: their capabilities (high risk badged, never in red) and their helper's permissions; unused helpers", async () => {
  const helper = { app: "Managr Clock", mod: "clock", title: "Clock", running: true, capabilities: [{ name: "automation:*", why: "Scripts." }, { name: "calendar", why: "Events." }], permissions: [{ title: "Calendars", why: "Events.", status: "allowed", settingsUrl: "u" }] };
  const m = await open({ helpers: [helper], unused: ["Managr Old"] });
  const tree = m.render();
  assert.match(tree.text(), /Clock.*Asks under its own name, Managr Clock\./s);
  assert.equal(tree.find(/^Scripts\.$/).style("text_color"), t.muted);
  assert.equal(tree.find(/^Events\.$/).style("text_color"), t.muted);
  // One quiet badge, for the high-risk one, in the warning role.
  const risk = tree.findAll((e) => e.kids.includes("High risk"));
  assert.equal(risk.length, 1);
  assert.equal(risk[0].style("border_color"), t.warning);
  assert.equal(risk[0].style("text_color"), t.warning);
  assert.equal(risk[0].style("bg"), undefined);
  // Deleting a helper is destructive: it acts on the second click.
  await m.fireArmed("delete-managr-old", "click");
  assert.deepEqual(m.called("deleteHelper"), []);
  await m.fireArmed("delete-managr-old", "click");
  assert.deepEqual(m.called("deleteHelper"), [["Managr Old"]]);
  m.unmount();
});

test("a mod you added with no helper: what it declares, and that Managr refuses the rest (MAN-36)", async () => {
  const notes = { app: null, mod: "notes", title: "Notes", running: false, capabilities: [{ name: "windows", why: "Lists windows." }, { name: "managrSettings", why: "Keeps apps." }], permissions: [] };
  const m = await open({ helpers: [notes] });
  const tree = m.render();
  assert.match(tree.text(), /Notes.*Uses only what it declares here\. Managr refuses anything else\./s);
  assert.doesNotMatch(tree.text(), /Asks under its own name, null/);
  assert.equal(tree.find(/^Lists windows\.$/).style("text_color"), t.muted);
  // Changing Managr's own settings reads as high risk: a badge, not red.
  assert.equal(tree.find(/^Keeps apps\.$/).style("text_color"), t.muted);
  assert.match(tree.text(), /managrSettings\s*High risk/);
  m.unmount();
});

test("Reset… asks first, and Cancel does nothing", async () => {
  const m = await open();
  await m.fire("reset", "click");
  assert.match(m.render().find("reset-confirm").text(), /Reset Managr's permissions\?/);
  assert.match(m.render().text(), /everything it allowed Managr: window access, Screen Recording, Calendars, Automation and the rest/);
  assert.match(m.render().text(), /Location stays as it is/);
  await m.fire("reset-cancel", "click");
  assert.equal(m.render().find("reset-confirm"), null);
  assert.deepEqual(m.called("resetPermissions"), []);
  m.unmount();
});

test("Reset, confirmed with a second click, resets through the host once, then asks for window access again", async () => {
  let resets = 0;
  const m = await open({}, () => {
    resets++;
    return null;
  });
  await m.fire("reset", "click");
  await m.fireArmed("reset-ok", "click");
  // The first click only names the act.
  assert.equal(resets, 0);
  assert.equal(m.render().find("reset-ok").text(), "Reset Permissions");
  await m.fireArmed("reset-ok", "click");
  assert.equal(resets, 1);
  assert.deepEqual(m.called("openSetup"), [["windows"]]);
  assert.match(m.render().find("reset-note").text(), /^Reset\. Managr asks for window access now/);
  assert.equal(m.render().find("reset-confirm"), null);
  m.unmount();
});

test("a reset that fails says what, and setup doesn't open (one command resets everything)", async () => {
  const m = await open({}, () => "All: no");
  await m.fire("reset", "click");
  await m.fireArmed("reset-ok", "click");
  await m.fireArmed("reset-ok", "click");
  assert.deepEqual(m.called("openSetup"), []);
  const note = m.render().find("reset-note");
  assert.match(note.text(), /couldn't reset everything: All: no/);
  assert.equal(note.style("text_color"), t.danger);
  m.unmount();
});
