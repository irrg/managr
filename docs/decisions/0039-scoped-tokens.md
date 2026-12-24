# 0039. Scoped tokens: a theme overrides tokens for one mod by name

2026-12-23. Accepted. Builds on 0036 and 0038. Linear MAN-28.

## Decision

A theme file may have a `mods` block: for each mod, by name, overrides
of `semantic` roles (light and dark as usual), `component` tokens, and the
`radius`, `space` and `type` scales. They're merged over the resolved
theme, object by object, for that mod only. References resolve against
the theme's primitives, as everywhere; a mod's block can't add primitives.
Its scale steps are literal numbers, and they move that mod's tokens built
on them (`"radius": { "md": 0 }` makes every `{radius.md}` token 0 for it).

`theme()` gives a mod its own view, chosen by the name the mod was loaded
as. Every copy of a mod is loaded under its own name, so scope follows
the mod, never its host: a section's `apps` gets `apps`'s overrides, not
`rail`'s; a tile's `titlebar` gets `titlebar`'s. The two sizes Rust reads
on a mod's behalf follow too (a tile's bar height as `titlebar` sees it,
Preferences' sidebar width as `managr-preferences` does).

The block is checked with the rest of the theme: an unknown key, role or
token, or a reference to nothing, makes the whole theme unusable, with
`mods.<name>.…` in its `.error`. A mod that isn't installed is only a
warning in `managr check <theme.json>`.

## Why

One mod's look is a theme's business, not the mod's: a mod keeps reading
`theme()` and nothing in it changes. Keeping it in the theme file, not
settings.json, means a theme carries its whole look, and one check covers
it. Scoping by the loaded mod's name is what the host module already
knows, so embedding can't leak a host's overrides into its children.

Resolving each mod's view when the theme loads (not on each `theme()`
call) finds broken overrides at once and costs nothing per frame.

## Considered

- Overrides in settings.json (`mods/README.md` said so before): a second
  place for looks, and settings.json isn't checked as a theme.
- A host's overrides reaching the mods it embeds: handier for "the whole
  rail", but it breaks "your box, and only your box" (section 6a), and a
  mod would look different in each host.
- Scoped primitives (a colour group per mod): two meanings for a
  reference. Not now.

## Costs

- Managr's own Rust-drawn windows and herdr's base components keep the
  unscoped theme.
- An unknown mod name passes silently at load (only `managr check` warns).
