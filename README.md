<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/icon-dark.svg">
  <img src="docs/icon-light.svg" alt="Managr's icon" width="128">
</picture>

# Managr

Signal management for macOS, not just window management. A Dock or a window
switcher can tell you that an app has a window or two. Managr integrates
with your apps deeply enough to tell you what's going on in them and what
wants you: an agent waiting on a question, the next meeting, what's playing,
and the action that deals with each.

Underneath, Managr is a few pieces, none tied to one way of showing things:

- **Integrations** with apps (Apple Events, Accessibility, EventKit, herdr)
  that read what's going on in them.
- **A signal bus** that apps, scripts and hooks send to: "this wants you",
  with the action that resolves it.
- **A window reader** that follows your apps' windows through
  Accessibility, on `rift-sys`, the Accessibility layer of
  [Rift](https://github.com/acsandmann/rift). Managr isn't a window
  manager: it doesn't move or tile windows, and 0.1 has no spaces.
- **Mods**: small JavaScript views on [herdr](https://herdr.dev)'s mod
  runtime that draw everything you see and talk to apps through Managr.

What you see is made of mods. The first is the Rail, a Dock replacement
in progress: your apps on any edge of the screen, with the
running dot, badges and pinning you'd expect, and a popover for each app
that shows what's going on in it. The Rail is one surface, not the core:
others can be built from the same pieces.

Early and changing quickly.

## Requirements

- macOS 26 or 27, the last two releases. Older releases are untested, so
  the app asks for macOS 26.
- Accessibility permission, for reading your apps' windows and the Dock's
  badges. macOS reads it only at launch, so relaunch Managr after granting
  it.
- Automation permission for the apps mods talk to (Music, Finder for the
  Trash, browsers for their tabs), and Calendars for the calendar mod. macOS
  asks for each the first time.

## Build

Managr builds against `rift-sys`, a crate in a fork of Rift, checked out
next to this repo:

```
src/
  managr/   https://github.com/irrg/managr
  rift/     https://github.com/irrg/rift, branch managr
```

```sh
git clone https://github.com/irrg/managr.git
git clone -b managr https://github.com/irrg/rift.git
```

herdr's runtime comes from [herdr-app](https://github.com/herdrdev/herdr-app),
which Cargo fetches at the commit pinned in `app/Cargo.toml`.

```sh
app/bundle.sh
```

This builds `Managr.app` and installs it in `/Applications`: the menu bar
item only works fully for apps run from there. A release build takes a few
minutes, mostly for QuickJS. Then launch it through `open`, since running the
binary directly loses its Accessibility permission:

```sh
pkill -x managr; open /Applications/Managr.app
```

`npm test` runs the mods' tests in Node, then the app's tests (`cargo test`).

## Settings

Settings live in `~/.config/managr/settings.json`, one block per mod:
`rail` (side, position, size, auto-hide), `popover`, `windows` (pinned
apps) and any mod's own. Preferences › Mods edits the same file, with
each setting's default and an example in comments. Changes apply within a
second, and comments you add are kept.

## Mods

The built-in mods are in [mods/](mods). Your own go in
`~/.config/managr/mods/`, and one with the same name as a built-in replaces
it. Everything of yours is in `~/.config/managr/`: settings, mods, what mods
save (`storage/`), and the guide for coding agents (`AGENTS.md`), so an agent
opened there sees it all. To change a built-in mod, choose it in Preferences ›
Mods and click Edit a Copy; Use Built-in puts your copy in the Trash.
[mods/README.md](mods/README.md) is the mod spec:
what a mod's folder holds, the settings it can declare, and what it can ask
Managr for.

## Layout

- `app/`: the app, in Rust and [GPUI](https://www.gpui.rs).
- `mods/`: the built-in mods, and the mod spec.
- `test/`: Node tests for the mods' logic.
- `bin/`, `lib/`, `adapters/`, `herdr-mod/`, `devonthink/`, `docs/`,
  `schema/`: an older signals pipeline on herdr-core, from when Managr was a
  signals inbox. The app no longer uses them.

## License

Managr is licensed under the [Apache License 2.0](LICENSE). It includes
part of Rift (modified: its Accessibility layer) and parts of herdr-app, both also under Apache-2.0; see
[NOTICE](NOTICE). The app ships both files in `Contents/Resources`.
