# Sidestep — Project Instructions

Robb's macOS rail: a thin bar at the screen's left edge with spaces, Dock-style apps, and popovers that show an app's windows, a browser's tabs, or a widget. It embeds a window manager (a Rift fork) and herdr's mod runtime. It was called marmot until December 2026, and the README still describes the older signals inbox.

Design doc (Claude Docs): https://claude.ai/artifact/PisaRc2wsP1tpsZ6TPVEEi. Its "Items and places" section is current. Older sections still mention AeroSpace.

## Layout
- `app/`: the Rust/GPUI app. `main.rs` holds the rail and popovers. `items.rs` is the item model (every row in a popover is an `Item` with actions). `pinned.rs` keeps Dock-style pinned apps. `pin.rs` holds the AppKit glue (glass, running apps, front window). `tabs.rs` reads browser tabs through Apple Events. `calendar.rs` reads EventKit. `widgets.rs` hosts widgets.
- `widgets/<name>/`: widgets, written like herdr mods. Each has a `mod.json` (`"app": "<bundle id>"` puts it in that app's popover) and a `main.js` exporting a `View`. Keep pure logic in a sibling file (`track.js`, `day.js`) so `test/` can run it in Node.
- `bin/`, `lib/`, `adapters/`, `herdr-mod/`: the older signals pipeline on herdr-core (signals are hidden in the rail for now).

## Neighbors (path dependencies)
- `~/src/rift`, branch `sidestep` (irrg/rift): the window engine, embedded. Never push to upstream acsandmann/rift without asking.
- `~/src/herdr-app`: `herdr-shell` (Apache-2.0) and herdr's patched GPUI and QuickJS. `app/Cargo.lock` was seeded from herdr-app's lockfile, because newer crypto crates broke its runtime. If a dependency breaks, compare with herdr-app's lockfile first.

## Widgets
- The `sidestep` host module (in `widgets.rs`) offers `theme()`, `appleScript(source)` and `events(from, to)`. Keep it thin, like herdr's `herdr` module: logic belongs in the widget's JS.
- Click handlers are `(event, cx)`. Async work runs in `cx.spawn(async (cx) => { …; cx.notify(); })`, and polling uses `cx.timer.every(ms, …)`.
- Widgets hot-reload on save once their popover has opened. Changes to Rust host functions need a rebuild.
- herdr's API types are in `herdr-mod/sidestep-inbox/gpui-kit.d.ts`.

## Build, test, run
- `npm test`: Node tests, then `cargo test`.
- `app/bundle.sh`: builds `app/target/Sidestep.app` (bundle id `dev.irrg.sidestep`), signed so permissions survive rebuilds. Release builds take minutes because of QuickJS.
- Relaunch: `pkill -x sidestep; open --stdout /tmp/sidestep.log --stderr /tmp/sidestep.log app/target/Sidestep.app`. Launch through `open`: running the binary directly loses Accessibility.
- Permissions the app asks for: Accessibility (window engine; checked only at launch, so relaunch after granting), Automation per app (needs `NSAppleEventsUsageDescription`, otherwise macOS denies without asking), and Calendars.
- Settings live in `~/.config/sidestep/` (`pinned.toml`, `spaces.toml`, `look.toml`, `state.json`).

## Working here
- Commit only when Robb says "Commit". Then commit and push `main`. Use Conventional Commits.
- Robb tests the UI by hand. Don't drive it with automation without asking, and say what you haven't seen on screen.
- SIP stays on.
- GPL projects in `~/src/ref` (AltTab, DockDoor and others) are for ideas only. Never copy their code.
- Don't change Robb's system settings (`defaults write`, TCC and similar). Tell him the command instead.
