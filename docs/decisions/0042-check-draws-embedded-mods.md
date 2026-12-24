# 0042. A check draws a host's embedded mods

2026-12-24. Accepted. Linear MAN-34.

## Decision

`managr check --wait` or `--shot` of a host draws the mods it embeds with
`Mod()`, so a shot of the rail or a popover shows what's in it.

- **Inert as the host is.** Each embedded mod gets the check's module
  (stand-ins, samples, settings' defaults), a throwaway store in the
  check's scratch folder, and a scratch copy when its folder may not be
  written to (inside an app, or a `managr/ui` import outside your mods).
  No watcher, no `.error`.
- **A fresh Managr's mods.** Every mod is on, whatever settings.json says,
  and `route()` answers with the routes' defaults (it was null).
- **Whose mods.** Built-ins only, unless the checked mod is in your mods
  folder; then `mods::dir` finds yours first, as Managr does. herdr's own
  mods (in your herdr folder) aren't drawn.
- **Reported.** Each one drawn is printed after the host; one that fails
  to load or throws fails the host's check.
- **Props.** A popover checked with only a sampled app's `name` gets that
  app's bundle id, as the rail would give it.

## Why

Before, `Mod()` drew nothing in a check, so an agent couldn't see a host
with its content without the running app. Rendering them under the same
policy as the host keeps the check's guarantees (nothing written outside
the scratch folder, no settings read, the 20 s timeout) while showing the
real thing.
