# 0018. Rift floats; windows keep their frames, on screen

2026-12-15, 2026-12-16. Accepted. Superseded by 0028: Managr no longer embeds Rift; the fix goes upstream. Parked by 0029: the embedded Rift is on branch `spaces`.

## Decision

Rift runs in floating mode. Our fork keeps an open window's frame instead of shrinking it to 70% of the screen, and moves it back on screen if it hangs off.

## Why

Stacking made windows full screen, and the 70% shrink squeezed Herdr on every restart. Adobe apps reopen windows where they were parked (a screen corner), so a kept frame has to be on screen.

## Considered

- **Stack or traditional tiling.**

## Costs

- More to keep in step with upstream Rift.
