# Sidestep

Signal management for macOS, not just window management. A Dock or a window
switcher can tell you that an app has a window or two. Sidestep integrates
with your apps deeply enough to tell you what's going on in them and what
wants you: an agent waiting on a question, the next meeting, what's playing,
and the action that deals with each.

It shows this on a rail, a thin bar at the edge of the screen (right by
default) with your spaces and apps. Pointing at an app or space opens a
popover about it. Mods are small JavaScript views that do the integrating:
they draw the rail's tiles, the popovers and floating tiles, and they talk to
apps through Sidestep. Sidestep has a window manager built in (a fork of
[Rift](https://github.com/acsandmann/rift)) and runs mods on
[herdr](https://herdr.dev)'s mod runtime.

Early and changing quickly.

## Requirements

- macOS 26 or 27. Sidestep is built on Liquid Glass and doesn't support
  older releases.
- Accessibility permission, for the window manager. macOS reads it only at
  launch, so relaunch Sidestep after granting it.
- Automation permission for the apps mods talk to (Music, Finder for the
  Trash, browsers for their tabs), and Calendars for the calendar mod. macOS
  asks for each the first time.

## Build

Sidestep builds against its window manager, checked out next to this repo:

```
src/
  sidestep/     this repo
  rift/         https://github.com/irrg/rift, branch sidestep
```

herdr's runtime comes from [herdr-app](https://github.com/herdrdev/herdr-app),
which Cargo fetches at the commit pinned in `app/Cargo.toml`.

```sh
app/bundle.sh
```

This builds `Sidestep.app` and installs it in `/Applications`: the menu bar
item only works fully for apps run from there. A release build takes a few
minutes, mostly for QuickJS. Then launch it through `open`, since running the
binary directly loses its Accessibility permission:

```sh
pkill -x sidestep; open /Applications/Sidestep.app
```

`npm test` runs the mods' tests in Node, then the app's tests (`cargo test`).

## Settings

Settings live in `~/.config/sidestep/settings.json`, one block per mod:
`rail` (side, position, size, auto-hide), `popover`, `windows` (spaces and
pinned apps) and any mod's own. Preferences › Mods edits the same file, with
each setting's default and an example in comments. Changes apply within a
second, and comments you add are kept.

## Mods

The built-in mods are in [mods/](mods). Your own go in
`~/Library/Application Support/Sidestep/mods/`, and one with the same name as
a built-in replaces it. [mods/README.md](mods/README.md) is the mod spec:
what a mod's folder holds, the settings it can declare, and what it can ask
Sidestep for.

## Layout

- `app/`: the app, in Rust and [GPUI](https://www.gpui.rs).
- `mods/`: the built-in mods, and the mod spec.
- `test/`: Node tests for the mods' logic.
- `bin/`, `lib/`, `adapters/`, `herdr-mod/`, `devonthink/`, `docs/`,
  `schema/`: an older signals pipeline on herdr-core, from when Sidestep was a
  signals inbox. The app no longer uses them.

## License

Sidestep is licensed under the [Apache License 2.0](LICENSE). It includes
Rift (modified) and parts of herdr-app, both also under Apache-2.0; see
[NOTICE](NOTICE). The app ships both files in `Contents/Resources`.
