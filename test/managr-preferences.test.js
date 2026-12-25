import { test } from "node:test";
import assert from "node:assert/strict";
import { pickSelected, statusLook, permissionAction, usedBy, capabilityLine, capabilityTitle, OWN_CAPABILITIES } from "../mods/managr-preferences/prefs.js";

test("Preferences opens on the rail, else the first mod", () => {
  const mods = [{ name: "apps" }, { name: "rail" }];
  assert.equal(pickSelected(mods, "rail"), "rail");
  assert.equal(pickSelected(mods, "nope"), "apps");
  assert.equal(pickSelected([], "rail"), null);
});

test("a permission's look follows its status", () => {
  assert.deepEqual(statusLook("allowed"), { icon: "circle-check", tone: "good" });
  assert.deepEqual(statusLook("denied"), { icon: "circle-x", tone: "bad" });
  assert.equal(statusLook("unknown").icon, null);
});

test("a permission's button opens System Settings, none once allowed", () => {
  assert.equal(permissionAction({ status: "allowed" }), null);
  assert.deepEqual(permissionAction({ status: "denied" }), { kind: "settings", label: "Open Settings" });
});

test("who uses a permission, in words", () => {
  assert.deepEqual(usedBy([{ title: "Music", why: "Music mod: shows what's playing." }, { title: "Trash", why: null }]), ["Music mod: shows what's playing.", "Trash uses it."]);
  assert.deepEqual(usedBy([]), ["No mod uses this now."]);
});

test("automation:* reads as a warning; other capabilities as they are", () => {
  const broad = capabilityLine({ name: "automation:*", why: "Scripts things." });
  assert.equal(broad.broad, true);
  assert.match(broad.text, /any app/);
  assert.match(broad.text, /run anything/);
  for (const name of ["runCode", "automation:com.apple.Terminal", "automation:com.googlecode.iterm2", "automation:com.apple.systemevents"]) {
    const line = capabilityLine({ name, why: "x" });
    assert.equal(line.broad, true, name);
    assert.match(line.text, /run anything on your Mac/);
  }
  const web = capabilityLine({ name: "automation:com.google.Chrome", why: "x" });
  assert.equal(web.broad, true);
  assert.match(web.text, /signed-in web pages/);
  assert.equal(capabilityLine({ name: "automation:com.apple.Music", why: "x" }).broad, false);
  assert.deepEqual(capabilityLine({ name: "calendar", why: "Shows events." }), { text: "calendar: Shows events.", broad: false });
  assert.match(capabilityLine({ name: "calendar" }).text, /refuses/);
  const where = capabilityLine({ name: "location", why: "Shows the network." });
  assert.equal(where.broad, false);
  assert.equal(where.sensitive, true);
  assert.match(where.text, /Shows the network\./);
  assert.match(where.text, /Without it, the mod can't show the network's name\./);
});

test("the public IP reads as sensitive, and says it asks Cloudflare", () => {
  const line = capabilityLine({ name: "publicIP", why: "Shows it on a click." });
  assert.equal(line.broad, false);
  assert.equal(line.sensitive, true);
  assert.match(line.text, /asks Cloudflare for your public address when you click/);
  assert.match(line.text, /Shows it on a click\./);
});

test("network details read as sensitive, not high risk", () => {
  const line = capabilityLine({ name: "network", why: "Shows Wi-Fi." });
  assert.equal(line.broad, false);
  assert.equal(line.sensitive, true);
  assert.match(line.text, /Shows Wi-Fi\./);
});

test("the clipboard reads as sensitive, and says it only writes", () => {
  const line = capabilityLine({ name: "clipboard", why: "Copies the address you click." });
  assert.equal(line.broad, false);
  assert.equal(line.sensitive, true);
  assert.match(line.text, /put text on your clipboard/);
  assert.match(line.text, /can't read/);
  assert.match(line.text, /Copies the address you click\./);
  assert.match(capabilityLine({ name: "clipboard" }).text, /refuses/);
});

test("Managr's own capabilities say what they let a mod do (MAN-36)", () => {
  for (const name of ["windows", "badges", "signals", "agents", "controlApps", "shared", "managrSettings"]) {
    const line = capabilityLine({ name, why: "Because." });
    assert.equal(line.sensitive, true, name);
    assert.match(line.text, new RegExp(`\\(${name}\\): .+ Because\\.$`), name);
    assert.equal(capabilityTitle(name), OWN_CAPABILITIES[name].title);
  }
  assert.match(capabilityLine({ name: "signals", why: "x" }).text, /runs its action/);
  assert.equal(capabilityLine({ name: "managrSettings", why: "x" }).broad, true);
  assert.equal(capabilityLine({ name: "windows", why: "x" }).broad, false);
  assert.match(capabilityLine({ name: "windows" }).text, /refuses/);
});
