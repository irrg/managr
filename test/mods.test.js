// Every built-in mod follows the spec's basics (mods/README.md): a spec
// version, a title and an icon in mod.json, settings with defaults, and
// colors only from theme() in its script.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "mods");
const mods = readdirSync(root).filter((name) => existsSync(join(root, name, "mod.json")));

test("there are mods to check", () => {
  assert.ok(mods.length >= 8, mods.join(", "));
});

for (const name of mods) {
  test(`${name}: mod.json has the basics`, () => {
    const m = JSON.parse(readFileSync(join(root, name, "mod.json"), "utf8"));
    assert.match(String(m.spec), /^\d+\.\d+$/, "spec");
    assert.equal(m.spec, "0.2", "spec is current");
    assert.equal(typeof m.title, "string");
    assert.equal(typeof m.icon, "string");
    for (const [key, field] of Object.entries(m.settings ?? {})) {
      assert.ok("default" in field, `${key} has a default`);
      assert.ok(typeof field.title === "string" && field.title.length > 0, `${key} says what it does`);
      if (field.default === null || (Array.isArray(field.default) && field.default.length === 0)) {
        assert.ok("example" in field, `${key} shows an example in place of ${JSON.stringify(field.default)}`);
      }
    }
  });

  const script = join(root, name, "main.js");
  if (existsSync(script)) {
    test(`${name}: colors come from theme()`, () => {
      const source = readFileSync(script, "utf8");
      assert.doesNotMatch(source, /["'`]#[0-9a-fA-F]{3,8}["'`]/, "a hard-coded color");
    });
  }
}
