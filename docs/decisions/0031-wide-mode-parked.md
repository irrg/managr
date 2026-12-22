# 0031. Wide mode leaves main, parked on branch wide-mode

2026-12-22. Accepted. Builds on 0029 and 0030.

## Decision

Main loses the wide rail (names beside icons, on a side): the rail's
`wide` setting, its 188 pt width (`EXPANDED`, `WIDE_SPACES`) and the
edge-filling sizing that went with it (`widePinned`, `MIN_APP_ROWS`), the
drag past the largest icon size that switched to it, the apps mod's name
column and row layout, and the `wide` prop sections got. The rail is a
pure icon Dock. It all lives on branch `wide-mode` (ad47c6a), as the head
start for a TabTab-style switcher: a mod of its own, summoned, listing
every window and tab, signals first, with search, built from the same
section mods.

## Why

A list of windows with names is a switcher's job, not a Dock's. In the
rail it meant a second layout in the rail and the apps mod, a width and
sizing rules of its own, and props every section had to honour. A
switcher that's summoned can show names, tabs and signals without the
rail giving up an edge of the screen for them.

## Considered

- **Keep wide in the rail for 0.1.** Two layouts to test and document,
  for a mode the switcher replaces.
- **Keep it, switched off.** Dead code in the rail and the apps mod, and
  a prop in the spec nothing sets.

## Costs

- The branch drifts from main until the switcher picks it up.
- settings.json may still hold `rail.wide`. Nothing reads it; it stays
  as written, and the rail is narrow whatever it says.
- A mod that read the `wide` prop gets nothing, which reads as narrow:
  not a spec bump, a line in the change list.
