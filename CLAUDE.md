# Sidestep — Project Instructions

Signal management for macOS, not just window management: Sidestep integrates deeply with apps so the UI shows what's going on in them and what wants the user, beyond "this app has a window or two". The rail is how it shows that: a thin bar at the screen's edge (right by default) with spaces, Dock-style apps, and mods (popovers, rail tiles and floating tiles drawn by mods). The signals inbox was the first form of this; the rail replaced it, and the premise stands. It embeds a window manager (a Rift fork) and herdr's mod runtime. It was called marmot until December 2026. Licensed Apache-2.0: `NOTICE` credits Rift and herdr-app, and `bundle.sh` ships both files in the app.

Design doc (Claude Docs): https://claude.ai/artifact/PisaRc2wsP1tpsZ6TPVEEi. Its "Items and places" section is current. Older sections still mention AeroSpace.

## Support
- macOS 26 and 27 only (the last two releases; `LSMinimumSystemVersion` 26.0). Liquid Glass is assumed: there's no fallback for Macs without it. Sidestep is for AI-friendly users on current macOS, not a wide net.

## Layout
- `app/`: the Rust/GPUI app. `main.rs` holds the `Rail` view (its state, actions and drawing); around it, `placement.rs` (where the rail sits: sizes, its settings, geometry, Rift's gap), `popover.rs` (popovers: hover, the card, its mod), `drag.rs` (dragging apps, the rail's edges and dividers), `pointer.rs` (hover, click-through and auto-hide, 30 times a second), `services.rs` (what the rail listens to: the window manager, herdr, the menu bar, agents) and `ui.rs` (shared building blocks). `items.rs` is the item model (every row in a popover is an `Item` with actions). `settings.rs` reads and writes settings.json (comments kept, through jsonc-parser's syntax tree). `mods.rs` hosts mods and their routes. `prefs.rs` is Preferences (mods and their settings in a JSON editor, `json_edit.rs`; permissions). `spaces.rs` and `pinned.rs` are the windows mod's spaces and pinned apps (and Rift's config). `pin.rs` holds the AppKit glue (glass, running apps, front window). `tabs.rs` reads browser tabs through Apple Events. `calendar.rs` reads EventKit. `menubar.rs` is the menu bar item. `tile.rs` runs a mod as a tile (`Sidestep --tile <mod>`). `bus.rs` is the signal bus: the socket (`bus.sock` in Application Support, yours only), the store (`~/.config/sidestep/signals.json`) and the `sidestep signal put|done|ls` command.
- `mods/<name>/`: the built-in mods, written like herdr mods: a `mod.json` (spec, title, icon, optional `settings`, `surface`, `stack`, `launch`) and a `main.js` exporting a `View`. `mods/README.md` is the mod spec. Routes (which mod goes where; first match wins, `*` last) are `routes` in the `rail` and `popover` mods' settings, defaults in their `mod.json`. Keep pure logic in a sibling file (`track.js`, `day.js`) so `test/` can run it in Node.
- Your mods live in `~/Library/Application Support/Sidestep/mods/` (overriding built-ins by name), mod storage in `~/Library/Application Support/Sidestep/storage/`. The build copies `mods/` into `Sidestep.app/Contents/Resources/mods/`; a build run from the repo loads the repo's `mods/` (live reload).
- `bin/`, `lib/`, `adapters/`, `herdr-mod/`: the older signals pipeline on herdr-core, replaced by the app's own bus (`bus.rs`). The signal format in `docs/signal-format.md` still holds, plus `app` and `settle`.

## Neighbors
- `~/src/rift`, branch `sidestep` (irrg/rift): the window engine, embedded. Never push to upstream acsandmann/rift without asking.
- herdr-app (git dependency, pinned by `rev` in `app/Cargo.toml`): `herdr-shell` (Apache-2.0) and herdr's patched GPUI and QuickJS. Move the `rev` on purpose, in every entry at once. To try local herdr-app changes, point the entries at `../../herdr-app` paths for that session and don't commit it. `app/Cargo.lock` was seeded from herdr-app's lockfile, because newer crypto crates broke its runtime. If a dependency breaks, compare with herdr-app's lockfile at the pinned commit first.

## Mods
- `mods/README.md` is the mod spec, written to be handed to another person or model as the whole brief. Keep it in step with the `sidestep` module and `props()`.
- The `sidestep` host module (in `mods.rs`) offers `theme()`, `props()`, `appleScript()`, `events()`, `windowImage()`, `popoverWindow()`, `closeWindow()`, `moveWindow()`, `openPreferences()`, `tiles()`, `openTile()`, `quit()`, `settings()`, and the bus's `signals()`, `openSignal()` and `dismissSignal()`. Keep it thin, like herdr's `herdr` module: logic belongs in the mod's JS.
- Click handlers are `(event, cx)`. Async work runs in `cx.spawn(async (cx) => { …; cx.notify(); })`, and polling uses `cx.timer.every(ms, …)`.
- Mods hot-reload on save once loaded. Changes to Rust host functions need a rebuild.
- herdr's API types are in `herdr-mod/sidestep-inbox/gpui-kit.d.ts`.

## Build, test, run
- `npm test`: Node tests, then `cargo test`.
- `app/bundle.sh`: builds `app/target/Sidestep.app` (bundle id `dev.irrg.sidestep`), signed so permissions survive rebuilds, and installs it as `/Applications/Sidestep.app`: on macOS 27 the menu bar only fully handles apps run from Applications. Release builds take minutes because of QuickJS.
- Relaunch: `pkill -x sidestep; open --stdout /tmp/sidestep.log --stderr /tmp/sidestep.log /Applications/Sidestep.app`. Launch through `open`: running the binary directly loses Accessibility.
- Permissions the app asks for: Accessibility (window engine; checked only at launch, so relaunch after granting), Automation per app (needs `NSAppleEventsUsageDescription`, otherwise macOS denies without asking), and Calendars.
- Settings you edit live in `~/.config/sidestep/settings.json`, one block per mod: `rail`, `popover`, `windows` (spaces and pinned apps), and any mod's own. Preferences › Mods edits it, and changes apply within a second. `state.json` holds only what Sidestep tracks itself (app order, last space per app). `rift.toml` is generated from the settings.

## Working here
- Commit only when Robb says "Commit". Then commit and push `main`. Use Conventional Commits.
- Robb tests the UI by hand. Don't drive it with automation without asking, and say what you haven't seen on screen.
- SIP stays on.
- GPL projects in `~/src/ref` (AltTab, DockDoor and others) are for ideas only. Never copy their code.
- Don't change Robb's system settings (`defaults write`, TCC and similar). Tell him the command instead.
