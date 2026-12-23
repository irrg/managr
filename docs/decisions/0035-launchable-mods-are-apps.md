# 0035. Launchable mods are apps in ~/Applications/Managr

2026-12-23. Accepted. Builds on 0015, 0021, 0022 and 0034.

## Decision

Each switched-on mod with `"launch": true` (built in or yours; not
Preferences, which has its own place) has its tile's app in
`~/Applications/Managr/<title>.app`: the signed clone of Managr's program
a tile runs as (0015), moved there from Application Support's `Tiles/`,
with the mod's title, its Lucide icon drawn into an .icns, and its tile's
bundle id, `dev.irrg.managr.tile.<id>`. Opened with no arguments
(Spotlight, Finder, the rail), it shows the mod its Info.plist names, and
starts Managr first if it isn't running. Tiles of other mods stay in
`Tiles/`.

Managr keeps the folder in step every few seconds: it makes missing apps,
signs them again when Managr's program changes (a stamp in Application
Support's `Apps/`, never beside the app), remakes one whose title or icon
changed, and moves to the Trash those whose mod is off, removed or no
longer launchable. It only touches an app it made: a real folder, not a
link, whose Info.plist names a mod, the Managr.app it came from and that
mod's tile's bundle id. A name another app has taken is left to it (the
mod gets `<title> (<name>).app`, or no app). Nothing goes in
`/Applications`, and nothing asks for an admin password.

Managr's socket and mods' helpers answer a tile in either folder, still
only when it's signed with Managr's certificate and the hardened runtime
(0022), and only for its own mod.

`managr://open/<name>` (registered in Managr's Info.plist) and `managr
open <name>` open such a mod's tile or bring it forward. The link does
nothing else: the whole URL must be `managr://open/` and a plain name
(letters, digits, dashes), the mod must be launchable and on, nothing in
the link reaches the mod, and the same mod opens at most once every two
seconds. Anything else is refused with a line in the log.

## Why

Spotlight skips hidden folders such as `~/.config` and doesn't offer apps
from `~/Library` (Application Support's helpers), Launchpad shows only the
Applications folders, and Spotlight ignores symlinks, so a findable app
must be a real bundle in an Applications folder. `~/Applications` is the user's own, so no admin
rights are needed. One app per mod, with the tile's bundle id, means the
thing Spotlight opens is the thing ⌘-Tab, the Dock and the rail show: the
rail keeps it by that id like any app and shows its running dot.

Any web page or app can send a `managr://` link, so it gets one verb with
no arguments.

## Considered

- **A small launcher app** in `~/Applications/Managr` that asks Managr to
  open the tile: two apps per mod with different bundle ids, so the rail
  would keep one and see the other run, and ⌘-Tab would show the tile
  under an id nothing launches.
- **Symlinks** to the `Tiles/` apps: Spotlight doesn't index them.
- **`/Applications/Managr`**: needs admin rights and isn't the user's.
- **A link with props or more verbs**: anything a link carries comes from
  whoever sent it.

## Costs

- A launchable mod's app is visible in Finder; a rename or move by hand
  is undone or orphaned (a moved app is no longer in the folder; the mod
  gets a new one).
- Switching a mod off and on puts a copy in the Trash each time.
- The `Tiles/` app of a mod that became launchable is deleted, so Launch
  Services has one app per bundle id.
