# 0013. Mod surfaces are solid

2026-12-15. Accepted.

## Decision

Mods draw solid surfaces in `theme()` colors: no Liquid Glass and no blur. This replaces the glass rail and popovers of 2026-12-10 to 12-13.

## Why

Glass and blur come from the window server, which sees what's behind a window; a mod can't draw them. One look, drawn by mods, beats two paths.

## Considered

- **A glass setting a mod can ask for.** Possible later, as a window setting.

## Costs

- The glass look is gone.
- Shadows need room around a window: the rail keeps 24 pt that clicks pass through; popovers have none.
