# Sidestep — Project Instructions

Robb's macOS rail: a thin bar at the screen's edge (right by default) with spaces, Dock-style apps, and mods: popovers, rail tiles and floating tiles drawn by mods. It embeds a window manager (a Rift fork) and herdr's mod runtime. It was called marmot until December 2026, and the README still describes the older signals inbox.

Design doc (Claude Docs): https://claude.ai/artifact/PisaRc2wsP1tpsZ6TPVEEi. Its "Items and places" section is current. Older sections still mention AeroSpace.

## Layout
- `app/`: the Rust/GPUI app. `main.rs` holds the rail and popovers. `items.rs` is the item model (every row in a popover is an `Item` with actions). `pinned.rs` keeps Dock-style pinned apps. `pin.rs` holds the AppKit glue (glass, running apps, front window). `tabs.rs` reads browser tabs through Apple Events. `calendar.rs` reads EventKit. `mods.rs` hosts mods.
- `mods/<name>/`: the built-in mods, written like herdr mods: a `mod.json` (title, icon, optional `stack`, `launch`) and a `main.js` exporting a `View`. `mods/routes.json` decides which mod goes where (first match wins, `*` last). Keep pure logic in a sibling file (`track.js`, `day.js`) so `test/` can run it in Node.
- Your mods live in `~/Library/Application Support/Sidestep/mods/` (overriding built-ins by name), your routes in `~/.config/sidestep/routes.json` (checked first), mod storage in `~/Library/Application Support/Sidestep/storage/`. The build copies `mods/` into `Sidestep.app/Contents/Resources/mods/`; a build run from the repo loads the repo's `mods/` (live reload).
- `bin/`, `lib/`, `adapters/`, `herdr-mod/`: the older signals pipeline on herdr-core (signals are hidden in the rail for now).

## Neighbors (path dependencies)
- `~/src/rift`, branch `sidestep` (irrg/rift): the window engine, embedded. Never push to upstream acsandmann/rift without asking.
- `~/src/herdr-app`: `herdr-shell` (Apache-2.0) and herdr's patched GPUI and QuickJS. `app/Cargo.lock` was seeded from herdr-app's lockfile, because newer crypto crates broke its runtime. If a dependency breaks, compare with herdr-app's lockfile first.

## Mods
- `mods/README.md` is the mod spec, written to be handed to another person or model as the whole brief. Keep it in step with the `sidestep` module and `props()`.
- The `sidestep` host module (in `mods.rs`) offers `theme()`, `props()`, `appleScript()`, `events()`, `windowImage()`, `popoverWindow()`, `closeWindow()` and `moveWindow()`. Keep it thin, like herdr's `herdr` module: logic belongs in the mod's JS.
- Click handlers are `(event, cx)`. Async work runs in `cx.spawn(async (cx) => { …; cx.notify(); })`, and polling uses `cx.timer.every(ms, …)`.
- Mods hot-reload on save once loaded. Changes to Rust host functions need a rebuild.
- herdr's API types are in `herdr-mod/sidestep-inbox/gpui-kit.d.ts`.

## Build, test, run
- `npm test`: Node tests, then `cargo test`.
- `app/bundle.sh`: builds `app/target/Sidestep.app` (bundle id `dev.irrg.sidestep`), signed so permissions survive rebuilds, and installs it as `/Applications/Sidestep.app`: on macOS 27 the menu bar only fully handles apps run from Applications. Release builds take minutes because of QuickJS.
- Relaunch: `pkill -x sidestep; open --stdout /tmp/sidestep.log --stderr /tmp/sidestep.log /Applications/Sidestep.app`. Launch through `open`: running the binary directly loses Accessibility.
- Permissions the app asks for: Accessibility (window engine; checked only at launch, so relaunch after granting), Automation per app (needs `NSAppleEventsUsageDescription`, otherwise macOS denies without asking), and Calendars.
- Settings you edit live in `~/.config/sidestep/settings.json`, one block per mod: `rail`, `popover`, `windows` (spaces and pinned apps), and any mod's own. Preferences › Mods edits it, and changes apply within a second. `state.json` holds only what Sidestep tracks itself (app order, last space per app). `rift.toml` is generated from the settings. `look.toml` still holds the non-Liquid-Glass blur.

## Working here
- Commit only when Robb says "Commit". Then commit and push `main`. Use Conventional Commits.
- Robb tests the UI by hand. Don't drive it with automation without asking, and say what you haven't seen on screen.
- SIP stays on.
- GPL projects in `~/src/ref` (AltTab, DockDoor and others) are for ideas only. Never copy their code.
- Don't change Robb's system settings (`defaults write`, TCC and similar). Tell him the command instead.
