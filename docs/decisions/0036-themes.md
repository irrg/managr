# 0036. Themes: three tiers of tokens, Managr's look as the default preset

2026-12-23. Accepted. Builds on 0006, 0013 and 0034. Linear MAN-25.

## Decision

Managr's look is a theme: a JSON file (comments allowed) of tokens in
three tiers, after PrimeVue's design tokens (the idea, not its code):

- `primitive`: the raw values. Colour groups (the warm greys, the alert
  red, washes), `font.family`, the type scale (`title`, `headline`,
  `body`, `label`, `footnote`, `caption`, each `{ size, weight }`), and the
  `radius` and `space` scales. Literal values only.
- `semantic`: roles, each light and dark (one value for both, or
  `{ light, dark }`): `theme()`'s ten from before, plus `surface`,
  `raised`, `hover`, `selected`, `input`, `accent`, `onAccent`, `solid`,
  `onSolid`, `selection`, `working`, `blocked`, `done`, `idle`, named after
  herdr's where they mean the same.
- `component`: sizes (`row`, `button`, `menu`, `card`, `section`, `tile`).

Roles and tokens are a literal or a reference to a primitive
(`"{gray.900}"`), never to each other: one rule, no cycles, and changing
a primitive changes everything built on it.

Managr's own theme, `managr`, is `app/theme/managr.json`, built into the
program. Its values are exactly what Managr drew before (tests compare
every old `theme()` field and herdr's names with the old formulas), so
nothing on screen changed. A theme of yours is
`~/.config/managr/themes/<name>.json`, picked by `managr.theme` in
settings.json (unset: `managr`), and is laid over Managr's object by
object, so it may be partial. One Managr can't use is skipped whole:
Managr's is used, `<name>.error` goes beside the file (never through a
linked `themes/`, 0034), and the log and Preferences › Mods say why.
`managr check <theme.json>` reports the same problems. Managr and each
tile look at the setting and the file each second and redraw on a change.

`theme()` keeps every field and value it had and adds the rest
(`name`, `font`, `type`, `radius`, `space`, `component`). Managr's
Rust-drawn windows read the same resolved theme (palette.rs).

## Why

Tiers let a theme be small: a new palette is a few primitives, and a
design session can change one role or one size without touching mods.
Shipping the current look as the default preset, rather than as code,
means a theme of yours and Managr's are the same kind of thing, and the
fallback is always complete.

The setting is in a `managr` block, not a mod's: a theme is all of
Managr's look, its own windows too, and has to work without the rail.
A file of yours can't take the name `managr`, so the fallback can't break.

A broken theme falls back whole, not role by role: half of one theme
over another is a look nobody chose, and the error file says what to fix.

## Considered

- Roles referring to roles (`"hover": "{border}"`): handier, but two kinds
  of reference and cycles to check. Not now.
- Built-in mods moved onto the tokens now: that's MAN-26, with the design
  session's values. Until then the built-ins take every colour from the
  theme but draw their own sizes (the same numbers), so changing a size
  only changes mods that read it.

## Costs

- `theme()` colours stay in two formats (`#rrggbbaa`, and `#rrggbb` for
  `alert`, `quiet` and `onAlert`) to be exactly what they were.
- herdr's `hover` and `selected` (for herdr's own mods) stay its washes,
  not Managr's roles of those names, so they don't follow a theme yet.
- A poll each second per process (a stat of settings.json and the theme
  file).
