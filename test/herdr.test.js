import { test } from "node:test";
import assert from "node:assert/strict";
import { signalFor } from "../lib/herdr.js";
import { check } from "../lib/signals.js";

const term = (status, extra = {}) => ({ address: "w1:p2", state: "live", status, cwd: "/Users/x/src/sidestep", ...extra });

test("no status, no signal", () => {
  assert.equal(signalFor(term(undefined)), null);
});

test("exited terminals never signal", () => {
  assert.equal(signalFor(term({ state: "blocked" }, { state: "exited" })), null);
});

test("working and idle need nothing", () => {
  assert.equal(signalFor(term({ state: "working" })), null);
  assert.equal(signalFor(term({ state: "idle" })), null);
});

test("blocked is urgent, keeps its kind", () => {
  const s = signalFor(term({ state: "blocked", kind: "permission", app: "claude", msg: "Allow edit?" }));
  assert.equal(s.urgency, "high");
  assert.equal(s.kind, "permission");
  assert.equal(s.title, "claude needs you");
  assert.equal(s.detail, "Allow edit? · sidestep");
  assert.deepEqual(s.actions, [{ type: "focus-pane", label: "Open", terminal: "w1:p2" }]);
  check(s);
});

test("error and done", () => {
  const e = signalFor(term({ state: "error" }, { name: "reviewer" }));
  assert.equal(e.title, "reviewer stopped on an error");
  assert.equal(e.urgency, "high");
  const d = signalFor(term({ state: "done" }, { name: "reviewer" }));
  assert.equal(d.kind, "finished");
  assert.equal(d.urgency, "normal");
  check(e);
  check(d);
});

test("falls back to the address for a name", () => {
  assert.equal(signalFor(term({ state: "done" }, { cwd: undefined })).title, "w1:p2 finished");
});
