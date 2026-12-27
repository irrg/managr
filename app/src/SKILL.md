# Managr: write the person's mods

Managr is signal management for macOS: it shows what's going on in the
person's apps and what wants them. Everything visible is a mod: a folder
with a `mod.json` and a `main.js` exporting a `View`, run on herdr's mod
runtime. A mod appears in a window of its own or inside another mod, its
host; the rail at the screen's edge is the host Managr ships. Managr gives
mods facts and verbs through the `managr` module.

## Where things live

Everything is in `~/.config/managr/`:

- `mods/<name>/`: the person's mods. Make new mods here. A folder with a
  built-in mod's name replaces that mod.
- `settings.json`: one block per mod. The person edits it (or Preferences ›
  Mods); read it with `settings()`.
- The guide: `AGENTS.md` (the mod spec, then the parts of herdr's guide
  true for Managr), with `gpui-kit.d.ts` (elements) and `managr.d.ts` (the
  `managr` module) beside it. Managr rewrites them on every start; the
  person's own notes are in `AGENTS.local.md`. Read `AGENTS.md` (and
  `AGENTS.local.md` if present) before writing a mod.
- `storage/` and `state.json` are Managr's: don't edit them.
- Don't edit the built-in mods inside `Managr.app`.

## The command

`managr` below is Managr's program. If `command -v managr` finds nothing,
use the full path, `/Applications/Managr.app/Contents/MacOS/managr` (the
person can put `managr` on PATH from Preferences › Write Mods with AI).

## Before you start

Know what the person wants before writing anything. A mod draws
something, and a host decides where it appears; settle both:

- What it shows.
- Where it should appear: a window of its own (a tile, `"launch": true`),
  or a host's place. Today that's the rail's spots (in place of an app's
  icon, a section along the rail, or an item) or a card (an app's, when
  you hover it, or an item's).

If they haven't said what the mod should do, or either is unclear, ask
them. Don't guess from the folder's name. Ask too before declaring a
capability they might not expect. `AGENTS.md` opens with which kind of
mod to make for each.

## The loop

1. Edit the mod.
2. Check it:

   ```sh
   managr check ~/.config/managr/mods/<name>
   ```

   It checks `mod.json` and loads and renders the view once, without
   Managr running. It exits nonzero with the exact error (file, line,
   message). `--place rail|section|popover|tile|surface` picks what `props()` says.
   For a mod that reads data asynchronously (events, Wi-Fi, anything in
   `cx.spawn`), add `--wait 1000` (at most 5000 ms): the check then lets
   it run that long, draws it again, fails if it throws, and prints what
   it describes, filled in with sample facts.
3. Look for `<name>.error` in `~/.config/managr/mods/`: Managr writes it when your
   mod fails to load or its view throws in the running app, and deletes it
   once the mod loads cleanly.
4. See it in the running app:

   ```sh
   managr shot /tmp/managr-shot.png    # then look at the picture
   ```

   It saves a PNG of what Managr draws (the rail and any open popover or
   menu, laid out as on screen) and prints its absolute path; `--mod <name>`
   takes only that mod's window. Managr draws its windows again into the
   picture, so it needs no Screen Recording permission and shows nothing
   but Managr. Managr must be running, with pictures on: they're off until
   the person turns on "Let agents take pictures" in Preferences › Write
   Mods with AI (installing the Agent Skill or the `managr` command there
   turns it on). If `managr shot` says shots are off, tell them that; don't
   change settings.json to turn it on. A tile (an app of its own) is in it
   only with `--mod <name>`, while the tile is open. To open a
   launchable mod's tile (`"launch": true`, switched on), run
   `managr open <name>` (the same as the link `managr://open/<name>`).

Never call a mod done without a passing check. A plain check renders only
the first frame; `--wait <ms>` adds a second, after async reads settle.
With `--wait` or `--shot`, a host's embedded `Mod()`s are drawn too, inert
as the host is (built-ins, or yours when the host is yours), and printed as
`embedded <name> (<key>):`. Clicks still don't run, so look with
`managr shot` once the mod is placed, and say what you haven't seen on
screen.

During a check `checking()` (from `"managr"`) is true: skip side effects with
`if (checking()) return;`. Verbs that act (`appleScript`, `raiseWindow`,
`openSurface`, `setSetting`, `request`…) do nothing then and warn, and
`settings()` gives the schema's defaults. `apps()`, `windows()`,
`wifiInfo()`, `networkRates()` and `events()` answer with small fixed
samples, each marked `sample: true` (never this Mac's data), and are
refused without their capability, as in Managr. Read once in a check
rather than skipping the read, so `--wait` shows the mod with data.

## Rules

- Capabilities: a call macOS guards (AppleScript, calendar, window images,
  Location), network facts, the public IP (`publicIP()`, only on a
  click), writing the clipboard (`clipboard`; reading it is never
  allowed), and Managr's own facts and verbs (`windows` for `windows()`
  and `raiseWindow()`, `badges`, `signals`, `agents`, `controlApps` for
  `activateApp()`, `hideApp()`, `quitApp()` and `closeTile()`, `shared`
  for other mods' keys and settings, `managrSettings` to write the rail's
  or another built-in's settings)
  needs an entry in `capabilities` in `mod.json`,
  each with a `why`: one plain sentence saying what the mod does with it.
  Undeclared calls, and capabilities without a `why`, are refused.
- `share(key, value)` takes only keys under the mod's own name
  (`<name>` or `<name>.…`, such as `pomodoro.left`); the rail's keys
  (`rail.frame`, `lit`, `app-drag`, `app-drop`) and `spaces.*` aren't a
  mod you add's to write. `managr check` refuses the rest.
- A button that grants, resets or installs something takes `guarded: true`
  (`managr/ui`), with `watchGuard(cx)` called once in `init`: it works only
  once its window has been clear (`windowClear()`) for half a second.
- Colours come from `theme()`. Never hard-code them: light and dark, and
  every theme, have to work. `theme()` also has the type scale, radii,
  spacing and component sizes (the spec's "Themes").
- Don't stop, restart or relaunch Managr, and don't edit `state.json`.
  Mods reload when saved.
