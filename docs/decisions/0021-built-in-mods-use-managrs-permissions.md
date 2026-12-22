# 0021. Built-in mods use Managr's permissions; mods declare capabilities

2026-12-17. Accepted. Its menu bar parts (items, hiding's file, the Menu Bar mod) left main with 0027.

## Decision

Built-in mods (loaded from Managr's own `mods/`, not overridden by a copy
of yours) are trusted: their privileged calls (AppleScript, tabs, calendar
events, window pictures, menu bar items) run in Managr with Managr's
permissions. A built-in mod in a tile asks Managr over its socket. Mods
from your mods folder, Edit a Copy included, keep their helper app
(0016). `mods::is_trusted` is the one rule.

Every mod declares what it uses in mod.json `capabilities`, each with a
`why` that Preferences › Permissions shows. A call needing an undeclared
capability is refused, for built-ins too (a test checks they declare all
they import). A mod you add needs a `why` per capability.

Menu bar hiding's file is opened by Managr through an Open panel and a
security-scoped bookmark (0020), not Full Disk Access.

## Why

One helper per built-in mod meant many entries in System Settings for
code that ships with Managr anyway. The split by mod only matters for
code you didn't get from Managr.

## Costs

- Permissions granted to the old built-in helpers ("Managr Music",
  "Managr Menu Bar"…) don't carry over: Managr asks again, and the old
  entries can be removed.
- Managr's socket answers only its own tile helpers (in `Tiles/`, signed
  with Managr's certificate), each for the mod it runs, re-checked in
  Managr. Builds without a certificate (ad hoc) can't use it. A mod's
  helper answers only Managr and that mod's tile, and checks the mod's
  capabilities itself (0022).
- A user copy of the Menu Bar mod can't see which items Managr hid
  (its helper can't open the file).
