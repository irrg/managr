# Managr: write the person's mods

Managr is signal management for macOS: it shows what's going on in the
person's apps and what wants them. Everything visible (the rail at the
screen's edge, its popovers, tiles) is a mod: a folder with a `mod.json`
and a `main.js` exporting a `View`, run on herdr's mod runtime. Managr gives
mods facts and verbs through the `managr` module.

## Where things live

- Mods: `~/Library/Application Support/Managr/mods/<name>/`. Make new mods
  here. A folder with a built-in mod's name replaces that mod.
- Settings: `~/.config/managr/settings.json`, one block per mod. The person
  edits it (or Preferences › Mods); read it with `settings()`.
- The guide: `AGENTS.md` in the mods folder, with `gpui-kit.d.ts` (elements)
  and `managr.d.ts` (the `managr` module) beside it. Managr rewrites them on
  every start; the person's own notes are in `AGENTS.local.md`. Read
  `AGENTS.md` (and `AGENTS.local.md` if present) before writing a mod.
- Don't edit the built-in mods inside `Managr.app`.

## The loop

1. Edit the mod.
2. Check it:

   ```sh
   /Applications/Managr.app/Contents/MacOS/managr check ~/Library/Application\ Support/Managr/mods/<name>
   ```

   It checks `mod.json` and loads and renders the view once, without
   Managr running. It exits nonzero with the exact error (file, line,
   message). `--place rail|section|popover|tile|surface` picks what `props()` says.
3. Look for `<name>.error` in the mods folder: Managr writes it when your
   mod fails to load or its view throws in the running app, and deletes it
   once the mod loads cleanly.

Never call a mod done without a passing check. A check renders only the
first frame: later async states, clicks and embedded `Mod()`s don't run, so
say what you haven't seen on screen.

During a check `checking()` (from `"managr"`) is true: skip side effects with
`if (checking()) return;`. Verbs that act (`appleScript`, `raiseWindow`,
`openSurface`, `setSetting`, `request`…) do nothing then and warn, and
`settings()` gives the schema's defaults.

## Rules

- Capabilities: a call macOS guards (AppleScript, calendar, window images,
  Location) or network facts needs an entry in `capabilities` in `mod.json`,
  each with a `why`: one plain sentence saying what the mod does with it.
  Undeclared calls, and capabilities without a `why`, are refused.
- Colours come from `theme()`. Never hard-code them: light and dark both
  have to work.
- Don't stop, restart or relaunch Managr, and don't edit `state.json`.
  Mods reload when saved.
