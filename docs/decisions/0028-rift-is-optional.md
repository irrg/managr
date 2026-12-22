# 0028. Rift is optional: spaces come from a mod that talks to real Rift

2026-12-22. Accepted. Replaces the embedded engine of 0018; its floating fix stays in the fork for now. Narrowed by 0029: 0.1 ships no spaces provider; the window reader and the provider contract stay, and the Rift mod waits for 0.2.

## Decision

Managr stops embedding Rift and stops tiling. It reads windows itself
(Accessibility: each app's standard windows, their titles, frames and
window ids, live; focus one), on `rift-sys`: Rift's Accessibility layer,
split into a crate of its own in our fork. Nothing of Rift's engine is
linked or runs. Without spaces, the rail's "here" apps are the
running apps with windows. Spaces come from a Rift mod. It talks over
Rift's Mach IPC (`git.acsandmann.rift`) to a Rift you install yourself
(Homebrew), and it publishes the current space and its apps through
`share()`. With the mod on, the rail shows that space's apps and the
spaces strip as a rail item. With it off, or with Rift not running,
nothing else changes: with no spaces provider on, the rail is a Dock
(pinned apps, running apps with windows, items) and nothing anywhere talks
of spaces. A provider is a mod with `"provides": "spaces"`: it shares
`spaces.current` and takes `request("spaces", …)` (mods/README.md, "Spaces
providers"). Managr stops generating `rift.toml`, and the
Rift mod's README gives the settings it expects: `mode = "floating"`,
virtual workspaces on, `default_disable = false`, and `manage = false`
for Managr and its mod apps.

## Why

Managr is signal management, not a window manager. Embedding Rift made
the window engine part of the core and kept a fork to rebase. A provider
mod keeps the core whole without it, and leaves room for others
(AeroSpace, macOS Spaces) later.

## Considered

- **Keep the fork embedded.** Rebases every few days, and every user
  gets a window manager.
- **Copy Rift's code into Managr, or write a reader from scratch.** It
  would miss what Rift's layer already handles (Electron apps, transient
  window aliases, apps still launching, observers).
- **Depend on all of `rift-wm`.** Its 51 dependencies for one corner.

## Costs

- The fork stays, as a crate split plus the floating fix; it needn't
  track upstream's engine.
- Spaces need a second install and Rift's own Accessibility permission.
- Rift's protocol has no version handshake: pin a tested version, and
  read answers defensively.
- Upstream Rift still shrinks windows over 70% of the screen on its
  first layout (fixed in our fork's 8cca4a8 and dc6f1fa). Upstreaming
  it is a PR for later, when Robb says.
