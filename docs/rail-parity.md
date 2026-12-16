# The Rail as mods

On 2026-12-15 the Rust Rail was rebuilt as mods (`rail`, `apps`, `spaces`,
`popover`, `app-menu`, `tag`, `drag-ghost`) and retired. Git history has the
step-by-step audit; this keeps what was decided along the way.

- **Badges:** as the Rust Rail's: a 14 pt pill with the signal bus's count
  only, red when urgent, else dark grey (`theme().quiet`, `onAlert`).
- **Look:** no glass or blur. The rail draws the `rail` surface (radius,
  edge, shadow) solid, with 24 pt of click-through room for its shadow;
  popovers take the `popover` surface's radius and edge, no shadow.
- **Hover and current colors:** one `tile` color for both, for now.
- **Popovers:** centered on their row beside a side rail, growing up above
  a bottom one; every fitted pop-up stays on screen and is unseen until
  drawn at its size; no window open/close animation.
- **Spaces switching:** apps new to the space fade in (120 ms); gone ones
  just go, so nothing slides.
- **Left rail:** icons sit `LEFT_NUDGE` (2 pt) right of center; the running
  dot sits round(icon × 0.15) in from the rail's edge, as before.
- **Agent app:** Managr and its tiles stay out of the Dock and ⌘-Tab, and
  may set the cursor in the background (`SetsCursorInBackground`).
