# 0041. Preferences in pages: settings as controls, themes, and Reset…

2026-12-23. Accepted. Linear MAN-30. Builds on 0017, 0021, 0036 and 0040. Amended 2026-12-25: Reset… runs `tccutil reset All dev.irrg.managr` (Robb's call), still for Managr's own bundle id only.

## Decision

Preferences is the design's (components.md §4 and §7): a sidebar panel
with the close button in place of the window's own (Preferences' tile has
no title bar mod), and five pages, Rail, Mods, Theme, Permissions and
Write Mods with AI, each with a title and one line. Built only from
`managr/ui` and theme tokens.

- **A page per mod.** Its settings are drawn from its `settings` schema:
  switches, lists to pick from, number and text fields. Lists and objects
  stay in the JSON editor, scoped to the mod's block. Writes go through
  `setModSetting`, which takes only a declared setting of its declared
  kind (a number in range, a choice among its options).
- **`needs` names a setting too.** Besides `"spaces"` (a provider), a
  setting's `needs` may name another of its mod's settings; Preferences
  disables it until that one is on (true, or set to something). Only what
  a schema says: the rail's `position` now needs `length`.
- **`description`** in mod.json: one line under a mod's title.
- **Needs a look** lists mods with an `.error` (yours) or a mod.json
  Managr can't use. A built-in's load failure only reaches the log.
- **Theme.** Rows for Managr's own, those that ship, and yours, with
  swatches (rail, surface, fg, accent); a click writes `managr.theme`.
  A warning row when pairs of the current theme's roles are under WCAG's
  contrast (text 4.5 to 1: fg, muted, dim, danger, warning and done on
  surface and raised, onAccent on accent, onAlert on alert and quiet;
  shapes 3 to 1: quiet on surface and on the rail), in light and dark.
  Duplicate Theme copies the current one to a new file, never over one
  that's there or through a link, and picks it.
- **Reset…** runs `tccutil reset All dev.irrg.managr` (it ran
  `tccutil reset <service>` for Accessibility, ScreenCapture, Calendar
  and AppleEvents until the amendment), only after a
  confirmation and a second click, only from Preferences, never in a
  check. Then setup's Windows step asks again; the rest are asked when
  next used. A bundle id that isn't plainly one is refused, since
  tccutil without one resets every app.
- **Optional permissions aren't asked for from Preferences.** A
  permission not yet asked reads "When needed": Preferences runs as a
  tile, so asking there would ask for the tile's app, not Managr.
  Window access' Allow opens setup's Windows step.

## Why

One long list of every mod's JSON was where settings went to be lost; a
page per mod puts its settings next to what it uses. The schema already
says each setting's kind, so controls cost no new declarations.

## Considered

- `tccutil reset All dev.irrg.managr`: also covers a service macOS 27.3
  may have added for window access, but resets what Managr doesn't use.
- A menu for choices: the design's one-of-several is check-mark rows.

## Costs

- If 27.3 keeps window access under a service other than Accessibility,
  Reset leaves it; System Settings' − does that by hand.
- Choices show every option as a row, which suits few options only.
- The Mods page lists mods, not the rail's sections (the design's Pinned
  apps and Running apps rows): sections stay in the rail's own page.
