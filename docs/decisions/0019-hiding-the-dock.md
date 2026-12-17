# 0019. Hiding the Dock is opt-in and restores

2026-12-16. Accepted.

## Decision

With `hide_dock` on and the rail showing, the Dock auto-hides with a delay long enough that it never comes up. Your Dock settings are saved first and put back when the rail or the setting is off, or Managr quits. Off by default; it'll be offered when onboarding exists.

## Why

So the rail can sit where the Dock was. Taking over someone's Dock has to be their choice, and undoable.

## Considered

- **Just auto-hide.** The Dock still slides up.

## Costs

- Each change restarts the Dock once (a second's flicker).
- ⌥⌘D still shows it.
