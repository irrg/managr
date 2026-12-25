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

## Amendment, 2026-12-25 (MAN-39)

The leftovers, by the same mechanism. Folded into what's there; no new
capability names.

| Call | Now |
| --- | --- |
| `raiseWindow()` | `windows` (it acts on what `windows()` reads) |
| `activateApp()` | `controlApps` (it opens any app that isn't running) |
| `settings(block)` of a block that isn't the mod's own or Managr's (`managr`, `rail`, a built-in's) | `shared` (another mod's data, like its shared keys), even when `writes` lists it: `writes` takes no `why` |
| `quit()`; `quitApp()`/`hideApp()` of Managr; AppleScript to Managr or its tiles | Only Managr's own mods (trusted now), whatever a mod you add declares |
| `closeWindow()`, `moveWindow()`, `setFrame()`, `setVisible()`, `ignoreMouse()` | A mod you add, or a built-in capped inside one, acts only on a window of its own (its tile, or a surface it's the mod of): refused when embedded with `Mod()` (a rail section, a popover's content, a rail item's card). Built-ins drawn by Managr as before |
| `closeSurface(id)` | A mod you add closes only surfaces it opened (the rail is surface 1) |
| `openSetup(step)` | Only Managr's own mods, as setup's other verbs and Preferences' are; a step that isn't setup's throws |
| `openTile(name)` | No capability; refused for a mod that isn't there or is off, and, from a mod you add, for one `tiles()` doesn't list (setup, the rail, a popover would run with Managr's grants in a tile) |

- **Quitting Managr isn't a capability.** No mod you add needs it, and a
  capability would put it one declaration away; `quitApp()` of Managr's
  id and a script to it were that path, now closed (Managr also never
  quits or hides its own process through `quitApp()`/`hideApp()`). Your
  copy of the Preferences item loses Quit Managr.
- **Window verbs are "own window only", not a capability.** That keeps
  the use that matters (a mod of yours in its own tile or surface
  closing, moving or hiding it) and takes away a section hiding,
  shrinking or closing the rail. Decided by the key Managr loaded the copy
  under (`embed:` is `Mod()`). A mod of yours drawn in a popover or a
  rail item's card (both embed it) can't close it any more; a stack of
  yours is your own tile, so its mods may.
- **`managr check`** refuses `quit()` and `openSetup()` for every mod (it
  runs each as yours; built-ins call them only on a click), and
  `quitApp()`/`hideApp()` of Managr. It can't know where a mod will be
  drawn, so the window verbs aren't refused there.
- **Left open, on purpose:** `apps()` (running apps are public to every
  process on macOS; listing them is what a Dock-like mod is) and
  `openPreferences(page)` (opens Managr's window at a page, no props).
  They act on nothing of yours a mod could read back.
- **Surface keys** of a mod you add are its own (`yours/<mod>/<key>`), so
  one can't close another's surface by opening something under its key;
  `closeSurface()` checks the opener again as it closes, so an id Managr
  is about to open can't be closed in advance.
- `Mod()`'s cache compares the mod's name with the key: a host drawing a
  different mod under a key it used before gets that mod, never the old
  one's view.

Still open, for the gate's design: unnamespaced `share()` writes; a mod
of yours opening a surface over a trusted window (clickjacking,
`openPreferences()` included); `writes` into another mod of yours'
block, which still needs no capability; and an Edit a Copy of a built-in
keeping its name, so its block counts as Managr's and any mod reads it.
