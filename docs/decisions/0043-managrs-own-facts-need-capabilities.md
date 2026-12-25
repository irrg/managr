# 0043. Managr's own facts and verbs need capabilities from mods you add

2026-12-25. Accepted. Linear MAN-36. Stage 1 of
`docs/research/2026-12-24-mod-gatekeeper.md`; nothing of the gate itself.

## Decision

What Managr answers itself, with what it already holds, now needs a
declared capability (with a `why`) from a mod you add, as macOS-guarded
calls did since 0021:

| Capability | Covers |
| --- | --- |
| `windows` | `windows()`: titles, read with Managr's window access |
| `badges` | `dockBadges()` |
| `signals` | `signals()`, `openSignal()` (runs a signal's action), `dismissSignal()` |
| `agents` | `agents()`, `focusPane()` |
| `controlApps` | `hideApp()`, `quitApp()`, `closeTile()` |
| `shared` | `shared(key)` of another mod's key |
| `managrSettings` | `setSetting()` into `managr` or a built-in mod's block (`rail`, `popover`, `windows`…), on top of `writes`; your copy of a built-in writing its own block too |

- **Refused the same way.** An undeclared call throws "<mod> didn't
  declare …" (`privileged::host_allowed`, through `privileged::check`),
  checked against mod.json now (re-read when it changes), not when the
  mod loaded.
- **Built-ins unaffected.** A built-in mod, trusted now, passes without
  reading anything: the rail draws as before. Built-ins declare what they
  use anyway (a test checks), so a copy of one keeps working.
- **`managr check` refuses them undeclared**, for every mod, as it already
  refused samples.
- **`shared()` without the capability** reads the rail's keys (`rail.frame`,
  `lit`, `app-drag`, `app-drop`), providers' (`spaces.current`), a key
  nobody shares, and keys the mod shared last itself.
- **`closeTile(pid)`** closes only a Managr tile, for every mod: it used to
  kill any process by pid.
- **Names and keys a mod passes are never paths:** `Mod()`, `openSurface()`
  and `openTile()` take only a mod's name, and a `Mod()` key can't name a
  storage file outside `storage/` (it could overwrite settings.json).
- **Preferences** words each one (Mods › a mod, and Permissions); a mod of
  yours that declares something but has no helper is listed under
  Permissions too. `managrSettings` is shown as high risk.

## Why

The audit found these open to any mod you add, with no capability and no
consent: window titles (subjects, documents, chats), the signal bus
(whose actions run commands), herdr's terminals, quitting apps, every
other mod's shared values, and the rail's settings (sections, routes,
`hide_dock`). Declaring them is cheap, reversible and uses the mechanism
that's already there; it doesn't decide the gate (consent cards, a
sealed store), which stays Robb's call.

## Considered

- **Refusing outright** (no capability for `rail` writes or other mods'
  keys). Safer, but breaks copies of built-ins (Edit a Copy of `apps`
  writes the rail's sections) with no way back but editing Managr.
- **Applying them to built-ins too**, as 0021 does for macOS calls. Same
  behaviour today, but a check of mod.json on every `shared()` the rail
  makes while drawing, for code that ships with Managr.
- **Titles only behind `windows`** (frames and ids free). Kept simple:
  the whole call.

## Costs

- A spec change that breaks mods you add using these until they declare
  them (spec 0.6's Changes).
- `share()` writes aren't namespaced: a mod you add can still set the
  rail's public keys (a drag in flight, the lit app). Copies of `apps`
  need to; left for the gate's design.
- Not covered: `apps()`, `activateApp()`, `raiseWindow()`, `openSurface()`
  (windows above the menu bar), `settings()` of other blocks.
