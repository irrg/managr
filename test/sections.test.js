// The rail's sections (decision 0030): reading them, the default built
// from the old settings, claiming and patterns, lengths, Keep in Rail and
// Remove from Rail, and dragging between sections.
import { test } from "node:test";
import assert from "node:assert/strict";
import { resolveSections, readSection, sectionLength, railParts, withSize, sectionsSet as railSet, STANDARD_ICON } from "../mods/rail/rail.js";
import { appsFor, matches, keptSource, keptOf, keptLists, keptWrites, dropPlan, keepItem, placeAt, firstClaimer, sectionsSet as appsSet } from "../mods/apps/apps.js";

const RUN = [
  { name: "Photoshop", bundle: "com.adobe.Photoshop", helper: false },
  { name: "Illustrator", bundle: "com.adobe.illustrator", helper: false },
  { name: "Safari", bundle: "com.apple.Safari", helper: false },
  { name: "Music", bundle: "com.apple.Music", helper: false },
];
const icon = (b) => `i/${b}`;
const bundles = (list) => list.map((a) => a.bundle);

test("the rail and the apps mod agree when sections are in use, and on what an apps section is", () => {
  for (const raw of [null, undefined, [], [{ apps: [] }], {}, "x", [3]]) assert.equal(railSet(raw), appsSet(raw), JSON.stringify(raw));
  const entries = [{ apps: ["a"] }, { running: true }, { mod: "apps", props: { apps: ["b"] } }, { items: ["trash"] }, { mod: "calendar" }, { name: "x" }, null, [1]];
  for (const e of entries) assert.equal(readSection(e)?.kind === "apps", keptOf(e) !== null, JSON.stringify(e));
});

test("patterns: ignoring case, * any run, nothing else special", () => {
  assert.ok(matches("com.adobe.*", "com.adobe.Photoshop"));
  assert.ok(matches("COM.apple.music", "com.apple.Music"));
  assert.ok(!matches("com.adobe.*", "comXadobe.x"));
  assert.ok(matches("*", "anything"));
  assert.ok(!matches("", "x"));
});

test("migration: without sections, the old settings make today's rail", () => {
  const r = resolveSections(undefined, { pinned: ["com.apple.iCal", "com.apple.Music"], items: ["trash", "preferences"], pinnedSize: 160 });
  assert.equal(r.source, "pinned");
  assert.deepEqual(r.problems, []);
  assert.deepEqual(
    r.sections.map((s) => [s.kind, s.index, s.apps ?? s.items, s.running ?? null, s.size]),
    [
      ["apps", 0, ["com.apple.iCal", "com.apple.Music"], true, 160],
      ["items", null, ["trash", "preferences"], null, null],
    ],
  );
  // An empty list is no sections; one that isn't a list says so.
  assert.equal(resolveSections([], {}).source, "pinned");
  const bad = resolveSections({ apps: [] }, {});
  assert.equal(bad.source, "pinned");
  assert.match(bad.problems[0], /isn't a list/);
  // Once set, sections are the source: the old keys don't count.
  const set = resolveSections([{ apps: ["x.y.z"] }], { pinned: ["a.b.c"], items: ["trash"], pinnedSize: 99 });
  assert.equal(set.source, "sections");
  assert.deepEqual(set.sections.map((s) => s.apps), [["x.y.z"]]);
});

test("the three forms, and entries left out", () => {
  const r = resolveSections([{ apps: ["a.b.c"], name: " Work ", size: 120 }, { items: ["trash"] }, { mod: "calendar", props: { big: 1 }, size: -3 }, { mod: "apps", props: { apps: ["d.e.f"], running: true } }, { nope: 1 }, "x"]);
  assert.deepEqual(r.sections.map((s) => [s.kind, s.index]), [["apps", 0], ["items", 1], ["mod", 2], ["apps", 3]]);
  assert.equal(r.sections[0].name, "Work");
  assert.equal(r.sections[0].size, 120);
  assert.equal(r.sections[2].size, null);
  assert.deepEqual(r.sections[2].props, { big: 1 });
  assert.equal(r.sections[3].running, true);
  assert.deepEqual(r.problems, ["section 5 isn't { apps }, { items } or { mod }: left out", "section 6 isn't { apps }, { items } or { mod }: left out"]);
});

test("only the first section with running takes in running apps; the rest are said", () => {
  const r = resolveSections([{ apps: [], running: true }, { apps: ["a.b.c"], running: true }]);
  assert.deepEqual(r.sections.map((s) => s.running), [true, false]);
  assert.match(r.problems[0], /^section 2: only the first section/);
});

test("claiming: an app shows once, in the first section that keeps it; the running apps take the rest", () => {
  const { sections } = resolveSections([{ apps: ["com.adobe.*"] }, { apps: ["com.apple.Music", "com.adobe.Photoshop"], running: true }]);
  const [work, main] = sections;
  assert.deepEqual(work.claimed, []);
  assert.deepEqual(main.claimed, ["com.adobe.*"]);
  const kept = (s) => bundles(appsFor("kept", RUN, { apps: s.apps, claimed: s.claimed }, [], icon));
  // The pattern takes both Adobe apps, running; Photoshop isn't shown again.
  assert.deepEqual(kept(work), ["com.adobe.Photoshop", "com.adobe.illustrator"]);
  assert.deepEqual(kept(main), ["com.apple.Music"]);
  // The running apps: those with a window no section keeps.
  const here = { here: { spaces: false, apps: [], windows: RUN.map((a, id) => ({ id, bundle: a.bundle })), elsewhere: [], list: [] } };
  assert.deepEqual(bundles(appsFor("space", RUN, { claimed: main.claimedAll }, [], icon, here)), ["com.apple.Safari"]);
});

test("a kept list: exact ids running or not, patterns their running apps, an exact id placing its app", () => {
  const got = appsFor("kept", RUN, { apps: ["com.adobe.*", "com.not.running", "com.adobe.illustrator", "COM.APPLE.MUSIC", "com.apple.Music"] }, [], icon);
  assert.deepEqual(got.map((a) => [a.bundle, a.running]), [
    ["com.adobe.Photoshop", true],
    ["com.not.running", false],
    ["com.adobe.illustrator", true],
    ["com.apple.Music", true],
  ]);
});

test("length: a section's size, else the mod's own scaled with the icon size, else it fits", () => {
  assert.equal(sectionLength(90, 40, 48), 90);
  assert.equal(sectionLength(null, 40, STANDARD_ICON), 40);
  assert.equal(sectionLength(null, 40, 48), 48);
  assert.equal(sectionLength(null, 100, 32), 80);
  assert.equal(sectionLength(null, null, 48), null);
  assert.equal(sectionLength(0, "x", 40), null);
  const parts = railParts(resolveSections([{ mod: "clock" }, { mod: "other", size: 70 }, { mod: "free" }]).sections, null, 48, "left", false, null, "row", (n) => (n === "clock" ? 40 : null));
  const mods = parts.filter((c) => c.mod);
  assert.deepEqual(mods.map((c) => [c.key, c.length, c.clips]), [["s0-clock", 48, false], ["s1-other", 70, false], ["s2-free", null, true]]);
  // The mod gets its length, and its own props under the rail's.
  assert.equal(mods[0].props.length, 48);
  assert.equal(mods[0].props.place, "section");
});

test("parts: lines between sections; the line after a kept list sizes it", () => {
  const parts = railParts(resolveSections([{ apps: ["a.b.c"] }, { apps: [], running: true }, { items: ["trash"] }]).sections, null, 40);
  assert.deepEqual(parts.map((c) => c.key), ["s0-kept", "line-1", "s1-kept", "line-1-running", "s1-running", "line-2", "s2-items"]);
  assert.deepEqual(parts.filter((c) => c.line).map((c) => c.sizes?.index ?? null), [0, 1, null]);
  // Wide, no line drags.
  assert.ok(railParts(resolveSections([{ apps: [] }, { apps: [], running: true }]).sections, null, 40, "left", true).filter((c) => c.line).every((c) => !c.sizes));
});

test("a size dragged is saved on its section, as written", () => {
  const raw = [{ apps: ["a"] }, { mod: "apps", props: { apps: [] }, size: 80 }];
  assert.deepEqual(withSize(raw, 0, 84), [{ apps: ["a"], size: 84 }, raw[1]]);
  assert.deepEqual(withSize(raw, 1, null), [raw[0], { mod: "apps", props: { apps: [] } }]);
});

// Where lists live, both ways.
const DEFAULT = keptSource(undefined, ["p.one", "p.two"]);
const RAW = [{ apps: ["a.one", "com.adobe.*"], name: "Work" }, { items: ["trash"] }, { mod: "apps", props: { apps: ["b.one"], running: true } }];
const SET = keptSource(RAW, ["ignored"]);

test("kept lists: section 0 is pinned without sections; by index with them", () => {
  assert.deepEqual(keptLists(DEFAULT), [["p.one", "p.two"]]);
  assert.deepEqual(keptLists(SET), [["a.one", "com.adobe.*"], null, ["b.one"]]);
  assert.equal(firstClaimer(keptLists(SET), "com.adobe.Photoshop"), 0);
  assert.equal(firstClaimer(keptLists(SET), "x.y"), -1);
});

test("Keep in Rail and Remove from Rail act on the app's section", () => {
  // Default: the pinned list.
  assert.deepEqual(keepItem(DEFAULT, 0, "space", "x.y"), { id: "keep", edit: { block: "windows", key: "pinned", value: ["p.one", "p.two", "x.y"] } });
  assert.deepEqual(keepItem(DEFAULT, 0, "kept", "p.one"), { id: "remove", edit: { block: "windows", key: "pinned", value: ["p.two"] } });
  // Sections: written back in the shape each was written in.
  const keep = keepItem(SET, 2, "space", "x.y");
  assert.equal(keep.id, "keep");
  assert.deepEqual(keep.edit.value[2], { mod: "apps", props: { apps: ["b.one", "x.y"], running: true } });
  assert.deepEqual(keep.edit.value.slice(0, 2), RAW.slice(0, 2));
  const remove = keepItem(SET, 0, "kept", "a.one");
  assert.deepEqual(remove.edit, { block: "rail", key: "sections", value: [{ apps: ["com.adobe.*"], name: "Work" }, RAW[1], RAW[2]] });
  // Kept by a pattern, a tile, or a section that isn't apps: nothing offered.
  assert.equal(keepItem(SET, 0, "kept", "com.adobe.Photoshop"), null);
  assert.equal(keepItem(SET, 0, "space", "tile:music"), null);
  assert.equal(keepItem(SET, 1, "kept", "a.one"), null);
});

test("placing a dropped app: before the entry showing in that gap", () => {
  assert.deepEqual(placeAt(["a", "b", "c"], "c", 0, ["a", "b"]), ["c", "a", "b"]);
  assert.deepEqual(placeAt(["a", "b"], "x", 9, ["a", "b"]), ["a", "b", "x"]);
  // A gap among a pattern's apps: before the pattern.
  assert.deepEqual(placeAt(["a", "com.adobe.*"], "x", 1, ["a", "com.adobe.Photoshop"]), ["a", "x", "com.adobe.*"]);
  // Without what was shown, the slot is the list's index.
  assert.deepEqual(placeAt(["a", "b"], "x", 1), ["a", "x", "b"]);
});

test("dragging: within a section, across a line into another's list, into the running apps, out", () => {
  const kept = (section, slot, shown) => ({ section, holds: "kept", slot, shown });
  // Reordered within the default's list.
  assert.deepEqual(dropPlan(DEFAULT, { bundle: "p.two", section: 0, holds: "kept" }, kept(0, 0, ["p.one"])), { lists: [["p.two", "p.one"]], order: false });
  // From one section's list into another's.
  const moved = dropPlan(SET, { bundle: "a.one", section: 0, holds: "kept" }, kept(2, 0, ["b.one"]));
  assert.deepEqual(moved.lists, [["com.adobe.*"], null, ["a.one", "b.one"]]);
  assert.deepEqual(keptWrites(SET, moved.lists)[0].value, [{ apps: ["com.adobe.*"], name: "Work" }, RAW[1], { mod: "apps", props: { apps: ["a.one", "b.one"], running: true } }]);
  // A running app kept by dropping it in a list.
  assert.deepEqual(dropPlan(SET, { bundle: "x.y", section: 2, holds: "space" }, kept(0, 1, ["a.one", "com.adobe.Photoshop"])).lists[0], ["a.one", "x.y", "com.adobe.*"]);
  // Kept by an earlier pattern: moving it to a later list can't show it there.
  assert.equal(dropPlan(SET, { bundle: "com.adobe.Photoshop", section: 0, holds: "kept" }, kept(2, 0, ["b.one"])), null);
  // Into the running apps: out of its list, their order saved.
  assert.deepEqual(dropPlan(DEFAULT, { bundle: "p.one", section: 0, holds: "kept" }, { section: 0, holds: "space", slot: 0, shown: [] }), { lists: [["p.two"]], order: true });
  // ...unless a pattern still keeps it: only the order.
  assert.deepEqual(dropPlan(SET, { bundle: "com.adobe.Photoshop", section: 0, holds: "kept" }, { section: 2, holds: "space", slot: 0, shown: [] }).lists, keptLists(SET));
  // Out past the inner edge: out of its list; let go elsewhere, back.
  assert.deepEqual(dropPlan(DEFAULT, { bundle: "p.one", section: 0, holds: "kept", out: true }, null).lists, [["p.two"]]);
  assert.equal(dropPlan(DEFAULT, { bundle: "p.one", section: 0, holds: "kept", out: false }, null), null);
  assert.equal(dropPlan(DEFAULT, { bundle: "x.y", section: 0, holds: "space", out: true }, null), null);
  // A tile only reorders among the running apps.
  assert.equal(dropPlan(DEFAULT, { bundle: "tile:music", section: 0, holds: "space" }, kept(0, 0, [])), null);
  assert.equal(dropPlan(DEFAULT, { bundle: "tile:music", section: 0, holds: "space" }, { section: 0, holds: "space", slot: 0, shown: [] }).order, true);
  // Into a section that isn't apps: back.
  assert.equal(dropPlan(SET, { bundle: "a.one", section: 0, holds: "kept" }, kept(1, 0, [])), null);
});

test("nothing written when nothing changed", () => {
  assert.deepEqual(keptWrites(DEFAULT, keptLists(DEFAULT)), []);
  assert.deepEqual(keptWrites(SET, keptLists(SET)), []);
});

import { liveKeep, keptExactly } from "../mods/apps/apps.js";

test("live lists: a section's list and claims as saved, like the rail's", () => {
  const { sections } = resolveSections(RAW);
  const apps = sections.filter((s) => s.kind === "apps");
  assert.deepEqual(liveKeep(SET, 0, "kept"), { apps: apps[0].apps, claimed: apps[0].claimed });
  assert.deepEqual(liveKeep(SET, 2, "kept"), { apps: apps[1].apps, claimed: apps[1].claimed });
  assert.deepEqual(liveKeep(SET, 2, "space").claimed, apps[1].claimedAll);
  assert.equal(liveKeep(SET, 1, "kept"), null);
  assert.deepEqual(liveKeep(DEFAULT, 0, "space"), { apps: [], claimed: ["p.one", "p.two"] });
  // Only an exact id is taken out by a drag out (the ghost says Remove).
  assert.equal(keptExactly(SET, 0, "A.ONE"), true);
  assert.equal(keptExactly(SET, 0, "com.adobe.Photoshop"), false);
});

test("a junk entry in one list doesn't make another section's write rewrite it", () => {
  const raw = [{ apps: ["a.b.c", "", 3] }, { apps: ["d.e.f"] }];
  const src = keptSource(raw, []);
  const lists = keptLists(src);
  lists[1] = ["d.e.f", "x.y.z"];
  assert.deepEqual(keptWrites(src, lists)[0].value[0], raw[0]);
});
