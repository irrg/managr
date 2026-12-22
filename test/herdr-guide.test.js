// The herdr guide sync (scripts/sync-herdr-guide): it copies herdr's text
// verbatim and nothing else, and the copy matches the herdr-app rev that
// app/Cargo.toml pins.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT, OUT, RECORD, PARTS, section, bullet, extract, render, pinnedRev, readSource, sha256 } from "../scripts/herdr-guide.js";

const SAMPLE = [
  "# Herdr app",
  "",
  "## Two programs",
  "",
  "herdr only.",
  "",
  "## Mods: `mods/<name>/`",
  "",
  "- `\"focusable\": true` does a herdr thing.",
  "  More of it.",
  "- The first time Herdr sees a folder, it docks one copy.",
  "  Saving any file reloads every copy in place.",
  "- A copy starts the first time it shows.",
  "",
  "### A mod",
  "",
  "```js",
  "# not a heading, inside code",
  "```",
  "Rules.",
  "",
  "### UI",
  "",
  "Chained builders.",
  "",
  "## Keep in mind",
  "",
  "Last.",
  "",
].join("\n");

test("a section is copied verbatim, to the next heading as high, code fences included", () => {
  assert.equal(section(SAMPLE, "### A mod"), "### A mod\n\n```js\n# not a heading, inside code\n```\nRules.");
  assert.equal(section(SAMPLE, "### UI"), "### UI\n\nChained builders.");
  assert.match(section(SAMPLE, "## Mods: `mods/<name>/`"), /### UI\n\nChained builders\.$/);
  assert.throws(() => section(SAMPLE, "## Not there"), /no "## Not there" section/);
});

test("a bullet is copied with its indented lines and nothing after", () => {
  assert.equal(bullet(SAMPLE, "- The first time Herdr sees a folder"), "- The first time Herdr sees a folder, it docks one copy.\n  Saving any file reloads every copy in place.");
  assert.throws(() => bullet(SAMPLE, "- Nope"), /no bullet/);
  assert.equal(extract(SAMPLE, { within: "## Mods: `mods/<name>/`", bullet: "- The first time" }), "- The first time Herdr sees a folder, it docks one copy.\n  Saving any file reloads every copy in place.");
});

test("the rendered guide is herdr's parts verbatim under Managr's notes, with the rev and the source's hash", () => {
  const parts = [{ heading: "### UI", title: "Building the UI", note: "Managr's note." }];
  const out = render(SAMPLE, "abc1234", parts);
  assert.match(out, /^<!-- Copied by scripts\/sync-herdr-guide from herdr-app's defaults\/AGENTS\.md at abc1234 \(sha256 [0-9a-f]{64}\)/);
  assert.ok(out.includes(`sha256 ${sha256(SAMPLE)}`));
  assert.ok(out.includes("## In Managr: Building the UI\n\nManagr's note.\n\n### UI\n\nChained builders.\n"));
  assert.ok(!out.includes("herdr only."));
});

test("the pinned rev is read from Cargo.toml, every entry agreeing", () => {
  const one = 'a = { git = "https://github.com/herdrdev/herdr-app", rev = "68723d07" }\nb = { git = "https://github.com/herdrdev/herdr-app", rev = "68723d07" }';
  assert.equal(pinnedRev(one), "68723d07");
  assert.throws(() => pinnedRev(one.replace(/68723d07" }$/, 'ffffffff" }')), /more than one rev/);
  assert.throws(() => pinnedRev("[dependencies]"), /no herdr-app rev/);
});

test("herdr's guide was copied at the herdr-app rev app/Cargo.toml pins", () => {
  const rev = pinnedRev(readFileSync(join(ROOT, "app/Cargo.toml"), "utf8"));
  const record = JSON.parse(readFileSync(RECORD, "utf8"));
  assert.equal(record.rev, rev, `herdr-app moved to ${rev} in app/Cargo.toml, but mods/guide/from-herdr.md is from ${record.rev}: run scripts/sync-herdr-guide`);
  const out = readFileSync(OUT, "utf8");
  assert.equal(sha256(out), record.sha256, "mods/guide/from-herdr.md was edited by hand: run scripts/sync-herdr-guide instead");
  assert.ok(out.includes(` at ${rev} `));
});

test("every part copied is in herdr's guide, word for word (when it's on this machine)", (t) => {
  const record = JSON.parse(readFileSync(RECORD, "utf8"));
  let md;
  try {
    md = readSource(record.rev);
  } catch {
    t.skip("herdr-app's guide at the pinned rev isn't on this machine");
    return;
  }
  assert.equal(sha256(md), record.sourceSha256);
  for (const part of PARTS) assert.ok(md.includes(extract(md, part)), part.title);
  assert.equal(render(md, record.rev), readFileSync(OUT, "utf8"), "run scripts/sync-herdr-guide");
});
