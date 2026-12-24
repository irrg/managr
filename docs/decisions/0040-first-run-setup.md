# 0040. First-run setup: three steps beside the rail, recorded once

2026-12-23. Accepted. Linear MAN-4, with MAN-31's findings. Builds on 0019,
0021 and 0039.

## Decision

Setup is a built-in mod, `setup`, opened as a surface that places itself
beside the rail (the rail shares its frame as `rail.frame`) and follows it.
Three steps, Rail, Windows and Dock, then Finished (components.md §6).

- **When.** On first launch only: no `setup` record in state.json, and
  nothing an earlier Managr left (rail settings, any key in state.json, or
  window access granted). Decided before the migrations, which write both
  files on a fresh install. An existing install is recorded as
  `{ done: true, existing: true }` and setup stays closed. A first launch
  is marked `{ first: true }` at once, so a first run left before Set Up
  Later or Done (a quit, a crash) opens again rather than reading as an
  existing install. Then from
  Preferences › Rail › Open Setup (over Managr's socket, answered only for
  Preferences' tile), and from the gear's quiet dot while window access was
  skipped.
- **Rail.** Picking an edge writes the rail's `side` at once. On first
  launch the choice starts at the Dock's edge (`com.apple.dock
  orientation`), and the rail moves there.
- **Windows.** `permissions::accessibility()`: `AXIsProcessTrusted()` false
  is Denied; true, with 27.3's all-applications check (its two constants
  looked up with `dlsym`, so 26 and 27.0–27.2 launch), Allowed or Partial
  ("Only some apps"); without those symbols, Allowed. No "Needs a restart":
  the reader picks a grant up live, so accessibility no longer sets
  `needsRelaunch`. Allow asks macOS once per run with the prompt and the
  all-applications target (Managr then shows under + › Recently
  Requested), opens `Privacy_Accessibility`, and the card polls each second.
  Instructions quote System Settings' own strings.
- **Dock.** Keep or Hide; written on Finish only (the existing `hide_dock`,
  0019), never on Set Up Later.
- **Its width** is a scoped `card.width` of 348 in Managr's theme's `mods`
  block (0039), not a number in the mod: the lint keeps mods free of
  sizes, and a theme can change it like any token.

## Why

A first run that asks for the one permission the rail needs, in place, with
the steps 27.3 makes people take by hand. Recording existing installs keeps
setup from appearing on Macs that were set up before it existed.

## Considered

- `managr://setup` for Preferences: any web page can send managr:// links
  (0035), so the socket instead.
- Opening setup again until Done: Set Up Later would come back every
  launch. The gear's quiet dot is the reminder.

## Costs

- The Dock's edge is read with `defaults`, as Dock hiding does.
- A theme of yours that sets `card.width` doesn't change setup's; it needs
  a `mods.setup` block.
- The design package's `managr.json` has no `mods` block; the test allows
  exactly setup's.
