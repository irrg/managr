# 0017. Preferences is a mod, always the built-in copy

2026-12-16. Accepted.

## Decision

Preferences is the `managr-preferences` mod, opened as a tile. Managr always loads the built-in copy, never yours.

## Why

Everything visible is a mod (0012). Preferences was native so it would work when a mod is broken; always using the built-in copy keeps that.

## Considered

- **Keeping the Rust window.**

## Costs

- JSON errors show as a line below the editor, not marked in the text.
- It needs herdr's runtime to work.
