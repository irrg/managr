# 0046. Your mods' windows can't cover Managr's approval windows

2026-12-25. Accepted. Linear MAN-41. Builds on 0043 and 0044; the first
part of the gatekeeper research's "Spoofing the gate"
(`docs/research/2026-12-24-mod-gatekeeper.md`, threat 3).

## Decision

**Approval windows.** `mods::APPROVAL_MODS` lists Managr's own windows
that ask for approval: Preferences (`managr-preferences`, a tile) and
setup's card (`setup`, a surface). A gatekeeper card joins with one line
there. Only the built-in copy, opened by Managr itself (not a surface a
mod opened, not inside a host of yours), counts (`mods::asks_approval`).

**Stacking.** Every surface sits at the status level (25), the rail and
popovers as before, and so do surfaces from mods you add. Approval windows
sit one above it (`pin::APPROVAL_WINDOW_LEVEL`, 26):

- setup's card always, and it's made key as it opens;
- Preferences while it's the key window; an ordinary window again (level
  0) when it isn't, so it doesn't float over your other apps.

Mods have no way to set a window's level (`setFrame()`, `setVisible()`
and `moveWindow()` keep it), and tiles are ordinary windows, so nothing
of a mod you add is above a key approval window, `ignoreMouse()` or not.

**Delay.** Buttons that grant, reset or install something are
`managr/ui` buttons with `guarded: true`: they work only once their window
has been clear for `GUARD_MS` (500 ms), and go off the moment it isn't.
Clear is `windowClear()`: on screen and not occluded, the key window, and
no on-screen window of any app (Managr's own included) above it that
overlaps it (frames, alpha and order from the window server; no names, no
Screen Recording). `watchGuard(cx)` samples it every 100 ms; the click
asks again. Each guarded control also waits `GUARD_MS` from when it's
first drawn with the window clear, and `rearmGuard()` (called as
Preferences changes page, setup changes step, and Reset… or Remove… shows
its confirm) starts every wait over: what appears under the pointer, as
when a mod you add calls `openPreferences("ai")` while Preferences is
open, doesn't work at once. A destructive button's confirm waits too.
Unarmed, a control draws as disabled, and a click on it is dropped and
starts its wait over, so clicking on and on never lands.

Guarded: Preferences' Reset (both clicks), the Agent Skill and command
installs (Install, Update, Replace), Allow and Fix… for window access,
Delete Helper, Move to Trash (removing a mod), the Hide the Dock switch and
mods' on/off switches (`toggle()` takes `guarded` too); setup's Allow…,
Open System Settings, Open Again and Finish (Finish can hide the Dock).

Built-ins otherwise behave as before. The setup card now sits above the
rail and popovers, and Preferences, while key, above the rail.

## Why

A mod you add could open a surface at the same level as everything
Managr draws, over Preferences (a normal window), and either draw a fake
over its Reset or Install (clicks passing through with `ignoreMouse()`),
or appear and vanish just as you click. Preferences' buttons and setup's
Allow change what Managr may do on your Mac.

## Considered

- **Preferences always at 26.** Simplest, but it would float over every
  app, even while you work elsewhere. Not key, it's disarmed instead.
- **Hiding surfaces of yours while an approval window is up**, as the
  research suggests for the gate card. Needs Preferences (its own process)
  to tell Managr; the level does the same job for overlap. Left for the
  gate card if it wants it.
- **The delay in Rust** (a timer per approval window). Harder to test;
  in `managr/ui` it runs in the harness on the fake clock.
- **700 ms**, as the research suggested. 500 ms, as asked; one constant.

## Costs

- A click on Preferences when it isn't key only makes it key: the button
  under it works half a second later. Same for setup's card after you
  click elsewhere.
- A window of another app over Preferences (a notification, a floating
  panel that overlaps it) keeps its buttons off until it goes.
- Setup's card, made key as it opens, takes the keyboard from the app in
  front until you click elsewhere.
- Nothing says why a guarded button stays off when another app's window
  covers it (an overlay, a screen-sharing frame). Since 2026-12-26: after
  2 s covered, a held control names the app over it (`windowCoveredBy()`,
  the window server's owner name, no Screen Recording).
- Preferences, while key, sits above the Dock and notification banners, and
  Mission Control may treat it as a floating window.
- Not covered: moving the window doesn't re-arm it (since 2026-12-26 it
  does: a move or resize starts every wait over); the menu bar item and
  keyboard shortcuts aren't guarded; a mod's own settings switches on its
  page aren't guarded.
