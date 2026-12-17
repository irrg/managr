# 0015. Managr is an agent app; tiles are helper apps

2026-12-16. Accepted.

## Decision

Managr stays out of the Dock and ⌘-Tab (`LSUIElement`, and an accessory app in GPUI). Each tile, Preferences included, runs as its own helper app (`Tiles/<mod>.app` in Application Support): a signed clone of Managr's program with the mod's name and icon.

## Why

Managr is a background thing, but a tile is a window you switch to, under its own name.

## Considered

- **Switching Managr to a regular app** while a window's open: the Dock icon flickers in and out.
- **Renaming the process** through LaunchServices: ⌘-Tab reads the bundle's name.
- **Links to Managr's program** instead of a clone: the process stays Managr's.

## Costs

- A helper app per tile, remade when Managr's program changes.
- Rift's rules match bundle ids exactly, so tile helpers aren't under Managr's rules.
