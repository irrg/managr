---
name: managr
description: "Use when making or changing Managr mods, the Managr rail or its sections, popovers and tiles, or Managr's settings (~/.config/managr/settings.json) on this Mac. Managr is a macOS signal manager whose whole UI is JavaScript mods; its `managr` command checks mods and takes pictures of them."
---
<!-- managr-skill 5: installed by Managr (Preferences › Mods › Write Mods with AI), which updates it when you click Update. Delete this line to keep your own version: Managr then asks before replacing it. -->

# Managr

Before writing or changing a Managr mod, the rail or Managr's settings,
run `managr --skill` and follow what it prints. If `command -v managr`
finds nothing, use the full path instead:
`/Applications/Managr.app/Contents/MacOS/managr`.

If the person hasn't said what the mod should do, or it's unclear what
it shows or where it should appear (a window of its own, or a host's
place such as the rail or an app's card), ask them before writing
anything; don't guess from the folder's name.

Everything is in `~/.config/managr`: read `AGENTS.md` there (and
`AGENTS.local.md`, if present): the whole mod spec. Settings are
`settings.json` there; make new mods in its `mods/` folder.

After every edit, run `managr check <mod folder>` until it passes. To see
the result in the running app, `managr shot /tmp/managr-shot.png`, then
look at the picture (if it says shots are off, ask the person to turn on
"Let agents take pictures" in Managr's Preferences › Write Mods with AI;
don't turn it on yourself). Never call a mod done without a passing check.
