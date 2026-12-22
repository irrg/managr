// The herdr guide sync (scripts/sync-herdr-guide): copies the parts of
// herdr-app's own mod guide (defaults/AGENTS.md) that are true for Managr
// too, verbatim, at the herdr-app rev pinned in app/Cargo.toml, into
// mods/guide/from-herdr.md. Each part sits under a short note on what's
// different in Managr. Managr appends that file to the AGENTS.md it writes
// into your mods folder (app/src/mods/folder.rs).
//
// Nothing of herdr's is written here: the script only copies what the
// source has, and fails if a part it expects is gone.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
export const OUT = join(ROOT, "mods/guide/from-herdr.md");
export const RECORD = join(ROOT, "mods/guide/from-herdr.json");
export const SOURCE = "defaults/AGENTS.md";

// What's copied, in order: a section by its heading line (to the next
// heading as high or higher), or one bullet of a list by how it starts.
// `title` heads Managr's note; `note` is Managr's own words.
export const PARTS = [
  {
    heading: "## What mods are written in",
    title: "What mods are written in",
    note: "Managr runs the same runtime (herdr-shell, at the herdr-app rev pinned in Managr's build), with Managr's own component catalog. The native animations (`frames`, `spin`, `loop`, `transition`, `spring`) are there; an embedded `Mod()` refuses `transition`. Managr's data and verbs are the `managr` module, described in `managr.d.ts`, not `herdr.d.ts`. The type files beside this guide in your mods folder (`gpui-kit.d.ts`, `managr.d.ts`) are the truth for Managr.",
  },
  {
    within: "## Mods: `mods/<name>/`",
    bullet: "- The first time Herdr sees a folder",
    title: "Reloading",
    note: "Managr doesn't dock mods into layouts: you place a mod with routes or as a rail section (sections 8 and 8a above), or open it as a tile. What this says about saving is true in Managr: saving a file in your mods folder reloads the mod in place, and a broken save keeps the old version running. That broken save only shows in Managr's log (`/tmp/managr.log` when started as section 9 says), not in a `herdr-app status`; a mod that fails to load or throws while drawing gets `<name>.error` in the mods folder. Mod commands and layouts are herdr's.",
  },
  {
    heading: "### A mod",
    title: "A mod's code",
    note: "Import from `\"managr\"`, not `\"herdr\"`. Managr has no `exec`, `hc`, `run`, `spaces()`, `window()` or `writeTextFile`: its facts and verbs are in section 4 above and `managr.d.ts`. Mods aren't trusted code in Managr: anything macOS guards needs a capability declared in `mod.json`, each with a `why` (section 2b). The rules about `init`, `render`, `cx`, timers, `cx.spawn`, native animation and `theme()` hold (without `window()`: a timer can't tell whether it's shown, so poll gently); the example is herdr's and won't run in Managr as written.",
  },
  {
    heading: "### UI",
    title: "Building the UI",
    note: "True in Managr as written, except what's about herdr's app: there are no terminals (`drag_paths`, drops onto terminals, `pane.split`), no feedback form, no `openOverlay` (Managr's pop-ups are `openSurface`, section 4a) and no `settings().zoom` (sizes are points; `props()` gives yours, section 3). Colours are `theme()`'s Managr tokens (section 4), not herdr's.",
  },
  {
    heading: "### Check before you finish",
    title: "Checking",
    note: "In Managr the command is `managr check <mod folder>` (section 9 above), and there are no link rules or `link.js`. Import `checking` from `\"managr\"`. Managr has no `exec`, `hc` or `writeTextFile`; during a check, Managr's verbs that act do nothing and warn.",
  },
];

// The level of a Markdown heading line (`## x` is 2), or 0.
function level(line) {
  const m = /^(#{1,6}) /.exec(line);
  return m ? m[1].length : 0;
}

// The lines outside code fences, as [index, line, inFence].
function scan(lines) {
  let fence = false;
  return lines.map((line, i) => {
    const toggles = /^\s*(```|~~~)/.test(line);
    const inFence = fence || toggles;
    if (toggles) fence = !fence;
    return [i, line, inFence];
  });
}

// A section, its heading line included, verbatim: to the next heading as
// high or higher outside code, trailing blank lines dropped.
export function section(md, heading, from = 0) {
  const lines = md.split("\n");
  const scanned = scan(lines);
  const start = scanned.findIndex(([i, line, inFence]) => i >= from && !inFence && line === heading);
  if (start < 0) throw new Error(`herdr's guide has no "${heading}" section any more: change PARTS in scripts/herdr-guide.js`);
  const lv = level(heading);
  const end = scanned.findIndex(([i, line, inFence]) => i > start && !inFence && level(line) > 0 && level(line) <= lv);
  return trim(lines.slice(start, end < 0 ? lines.length : end));
}

// One bullet, verbatim: its first line and the indented lines after it.
export function bullet(text, start) {
  const lines = text.split("\n");
  const first = lines.findIndex((l) => l.startsWith(start));
  if (first < 0) throw new Error(`herdr's guide has no bullet starting "${start}" any more: change PARTS in scripts/herdr-guide.js`);
  let end = first + 1;
  while (end < lines.length && lines[end].startsWith("  ")) end++;
  return trim(lines.slice(first, end));
}

function trim(lines) {
  while (lines.length && lines.at(-1).trim() === "") lines.pop();
  return lines.join("\n");
}

export function sha256(text) {
  return createHash("sha256").update(text).digest("hex");
}

// One part of the source, verbatim.
export function extract(md, part) {
  if (part.bullet) return bullet(section(md, part.within), part.bullet);
  return section(md, part.heading);
}

// mods/guide/from-herdr.md, from herdr's guide at `rev`.
export function render(md, rev, parts = PARTS) {
  const out = [
    `<!-- Copied by scripts/sync-herdr-guide from herdr-app's ${SOURCE} at ${rev} (sha256 ${sha256(md)}). Don't edit: run the script. -->`,
    "",
    "# From herdr's guide",
    "",
    "Managr runs mods on herdr's mod runtime, so parts of herdr's own guide hold here too. They follow verbatim, each under a note on what's different in Managr. Where herdr's text disagrees with a note or with the guide above, Managr's word wins. Your mods folder is `~/Library/Application Support/Managr/mods/` (herdr's text says `~/.config/herdr-app/`), and the type files beside this guide are the truth for Managr.",
  ];
  for (const part of parts) {
    out.push("", "---", "", `## In Managr: ${part.title}`, "", part.note, "", extract(md, part));
  }
  return out.join("\n") + "\n";
}

// The herdr-app rev app/Cargo.toml pins (every entry must agree).
export function pinnedRev(cargoToml) {
  const revs = [...cargoToml.matchAll(/github\.com\/herdrdev\/herdr-app",\s*rev\s*=\s*"([0-9a-f]+)"/g)].map((m) => m[1]);
  if (!revs.length) throw new Error("app/Cargo.toml pins no herdr-app rev");
  const distinct = [...new Set(revs)];
  if (distinct.length > 1) throw new Error(`app/Cargo.toml pins herdr-app at more than one rev (${distinct.join(", ")}): move them together`);
  return distinct[0];
}

// herdr's guide at `rev`: cargo's checkout of that rev, else `git show` in
// a herdr-app clone (HERDR_APP, else ~/src/herdr-app) that has it.
export function readSource(rev, { home = homedir(), clone = process.env.HERDR_APP ?? join(homedir(), "src/herdr-app") } = {}) {
  const checkouts = join(home, ".cargo/git/checkouts");
  if (existsSync(checkouts)) {
    for (const dir of readdirSync(checkouts).filter((d) => d.startsWith("herdr-app-"))) {
      const file = join(checkouts, dir, rev.slice(0, 7), SOURCE);
      if (existsSync(file)) return readFileSync(file, "utf8");
    }
  }
  try {
    return execFileSync("git", ["-C", clone, "show", `${rev}:${SOURCE}`], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  } catch {
    throw new Error(`can't find herdr-app's ${SOURCE} at ${rev}: build Managr once (cargo fetches it), or set HERDR_APP to a herdr-app clone that has that commit`);
  }
}
