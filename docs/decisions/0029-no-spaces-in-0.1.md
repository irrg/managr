# 0029. 0.1 ships without spaces; spaces and embedded Rift parked on branch spaces

2026-12-22. Accepted. Parks 0003, 0018 and 0028's spaces; 0028's window reader and provider contract stay.

## Decision

Main loses spaces, the embedded Rift and tiling: `wm.rs` and Rift's
recovery helper, the spaces mod, `rift.toml` generation with its gaps,
tile rules and shortcuts, last space per app (`lastSpaces()`), the managed
switch, `setGaps()`, `windowEngineStatus()`, the built-in provider's
engine calls, the spaces in Managr's menu, and the `windows` mod's
`spaces` and `all_spaces` settings. The `rift-wm` and `rift-client`
dependencies go; `rift-sys` stays, for the window reader and the Dock's
badges. It all lives on branch `spaces` (0be5661). The rail is a Dock:
pinned apps, running apps with windows, items. The provider contract
stays (`provides`, `provider()`, `request()`, `nextRequest()`,
`spaces.current`, `needs`), as the hook for a spaces provider you add. In
0.2, spaces come back as a mod in a rail section, through those hooks: a
Rift mod talking to a Rift you run yourself, over its IPC.

## Why

Spaces made 0.1 a window manager, which Managr isn't. Shipping it meant
a forked engine every user runs, Rift's rough edges in Managr's name, and
settings and menus about spaces that a Dock doesn't need. Without it, 0.1
is smaller and is what it says: signal management on a Dock.

## Considered

- **Keep the embedded engine for 0.1, strip it in 0.2 (0028's plan).**
  Ships what's about to go, and keeps the fork's engine in step until then.
- **Keep it, switched off.** Dead code that still writes `rift.toml` and
  keeps the spec and tests big.

## Costs

- Robb's own spaces work waits on the branch and drifts from main.
- settings.json may still hold `windows.spaces` and `all_spaces`, and
  state.json `managed` and `last_space`. Nothing reads them; they stay as
  written. `~/.config/managr/rift.toml` stays too, unused.
- Until a provider exists, Managr has no spaces at all; windows on other
  macOS Spaces aren't listed (0028).
