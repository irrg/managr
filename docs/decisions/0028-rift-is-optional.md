# 0028. Rift is optional: spaces come from a mod that talks to real Rift

2026-12-22. Accepted. Replaces the embedded engine of 0018; its floating fix moves upstream.

## Decision

Managr stops embedding Rift and stops tiling. It reads windows itself
(Accessibility: each app's standard windows, their titles, frames and
window ids; focus one). Without spaces, the rail's "here" apps are the
running apps with windows. Spaces come from a Rift mod. It talks over
Rift's Mach IPC (`git.acsandmann.rift`) to a Rift you install yourself
(Homebrew), and it publishes the current space and its apps through
`share()`. With the mod on, the rail shows that space's apps and the
spaces strip as a rail item. With it off, or with Rift not running,
nothing else changes. Managr stops generating `rift.toml`, and the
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
- **Take Rift's code into Managr.** That is a fork by another name. We
  take only the window reader's approach (Apache-2.0, credited).

## Costs

- Spaces need a second install and Rift's own Accessibility permission.
- Rift's protocol has no version handshake: pin a tested version, and
  read answers defensively.
- Upstream Rift still shrinks windows over 70% of the screen on its
  first layout (fixed in our fork's 8cca4a8 and dc6f1fa). That fix
  becomes an upstream PR, drafted for Robb first.
