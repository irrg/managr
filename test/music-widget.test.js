import { test } from "node:test";
import assert from "node:assert/strict";
import { parse } from "../mods/music/track.js";

test("playing and paused tracks", () => {
  assert.deepEqual(parse("playing\tClouston Bridge\tPaul Williams\t209.2\t266.1\n"), {
    state: "playing", title: "Clouston Bridge", artist: "Paul Williams", position: 209.2, duration: 266.1,
  });
  assert.equal(parse("paused\tA\tB\t1,5\t3,0").position, 1.5);
});

test("anything else is stopped", () => {
  assert.deepEqual(parse("stopped"), { state: "stopped" });
  assert.deepEqual(parse(""), { state: "stopped" });
  assert.deepEqual(parse(undefined), { state: "stopped" });
  // Not running: closed, which the rail shows apart from stopped.
  assert.deepEqual(parse("closed"), { state: "closed" });
});
