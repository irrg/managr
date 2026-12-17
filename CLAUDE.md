# Managr — Project Instructions

Signal management for macOS, not just window management: Managr integrates deeply with apps so the UI shows what's going on in them and what wants the user, beyond "this app has a window or two". The core is the integrations, the signal bus, the window manager (an embedded Rift fork) and mods (herdr's mod runtime), none tied to one surface. The rail (a thin bar at the screen's edge with spaces, Dock-style apps, popovers and tiles) is the surface that ships today, an example rather than the concept: keep the core usable without it. The signals inbox was an earlier surface; the premise stands. It was called marmot, then Sidestep, until December 2026. Licensed Apache-2.0: `NOTICE` credits Rift and herdr-app, and `bundle.sh` ships both files in the app.

Why it's built this way: `docs/decisions/` (one short record per decision; read the relevant ones before changing what they cover, and add one for a new decision). Design doc (Claude Docs): https://claude.ai/artifact/PisaRc2wsP1tpsZ6TPVEEi. Its "Items and places" section is current. Older sections still mention AeroSpace.

## Support
- macOS 26 and 27 only (the last two releases; `LSMinimumSystemVersion` 26.0). Nothing uses Liquid Glass or blur: everything visible is a mod, and mods' surfaces are solid. The minimum stays 26.0 until someone can test older releases (the realistic floor is macOS 14, for EventKit's full access). Managr is for AI-friendly users on current macOS, not a wide net.

## Layout
- `app/`: the Rust/GPUI app. It gives mods facts and verbs; everything visible is a mod. `main.rs` starts it all: Rift (`wm.rs`), the signal bus, `background.rs` (the menu bar item, mods' requests, the window engine's facts, signals settling, Rift's copy of the spaces) and the rail, a mod in a window of its own (`surface.rs`: mods as windows, and the pop-ups they open). `ui.rs` holds shared building blocks for Managr's own windows. `settings.rs` reads and writes settings.json (comments kept, through jsonc-parser's syntax tree). `mods/` (in `app/src`) hosts mods: their manifests and routes, the settings editor's text, and the `managr` host module, split by area under `mods/host/`. Preferences is a mod, `managr-preferences`, opened as a tile (`prefs.rs` opens it; Managr always uses the built-in copy); `permissions.rs` checks Managr's permissions and publishes them for it. `spaces.rs` and `pinned.rs` are the windows mod's spaces and pinned apps (and Rift's config). `pin.rs` holds the AppKit glue (windows over everything, click-through, frames, running apps). `tabs.rs` reads browser tabs through Apple Events. `calendar.rs` reads EventKit. `menubar.rs` is the menu bar item. `tile.rs` runs a mod as a tile (`Managr --tile <mod>`), each through a helper app of its own in Application Support's `Tiles/` (a signed clone of Managr's program, so ⌘-Tab shows its name). `bus.rs` is the signal bus: the socket (`bus.sock` in Application Support, yours only), the store (`~/.config/managr/signals.json`) and the `managr signal put|done|ls` command.
- `mods/<name>/`: the built-in mods (the rail itself is `rail`, with `apps`, `spaces`, `popover`, `app-menu`, `tag` and `drag-ghost`), written like herdr mods: a `mod.json` (spec, title, icon, optional `settings`, `surface`, `stack`, `launch`) and a `main.js` exporting a `View`. `mods/README.md` is the mod spec. Routes (which mod goes where; first match wins, `*` last) are `routes` in the `rail` and `popover` mods' settings, defaults in their `mod.json`. Keep pure logic in a sibling file (`track.js`, `day.js`) so `test/` can run it in Node.
- Your mods live in `~/Library/Application Support/Managr/mods/` (overriding built-ins by name; Preferences › Mods › Edit a Copy makes one, nothing is copied otherwise), mod storage in `~/Library/Application Support/Managr/storage/`. The build copies `mods/` into `Managr.app/Contents/Resources/mods/`; a build run from the repo loads the repo's `mods/` (live reload).
- `bin/`, `lib/`, `adapters/`, `herdr-mod/`: the older signals pipeline on herdr-core, replaced by the app's own bus (`bus.rs`). The signal format in `docs/signal-format.md` still holds, plus `app` and `settle`.

## Neighbors
- `~/src/rift`, branch `managr` (irrg/rift): the window engine, embedded. Never push to upstream acsandmann/rift without asking.
- herdr-app (git dependency, pinned by `rev` in `app/Cargo.toml`): `herdr-shell` (Apache-2.0) and herdr's patched GPUI and QuickJS. Move the `rev` on purpose, in every entry at once. To try local herdr-app changes, point the entries at `../../herdr-app` paths for that session and don't commit it. `app/Cargo.lock` was seeded from herdr-app's lockfile, because newer crypto crates broke its runtime. If a dependency breaks, compare with herdr-app's lockfile at the pinned commit first.

## Mods
- `mods/README.md` is the mod spec, written to be handed to another person or model as the whole brief. Keep it in step with the `managr` module and `props()`.
- The `managr` host module (`app/src/mods/host/`, declarations in `mods/declarations.rs`) offers `theme()`, `props()`, `appleScript()`, `events()`, `windowImage()`, `closeWindow()`, `moveWindow()`, `openPreferences()`, `tiles()`, `openTile()`, `quit()`, `settings()`, and the bus's `signals()`, `openSignal()` and `dismissSignal()`. Keep it thin, like herdr's `herdr` module: logic belongs in the mod's JS.
- Click handlers are `(event, cx)`. Async work runs in `cx.spawn(async (cx) => { …; cx.notify(); })`, and polling uses `cx.timer.every(ms, …)`.
- Mods hot-reload on save once loaded. Changes to Rust host functions need a rebuild.
- herdr's API types are in `herdr-mod/managr-inbox/gpui-kit.d.ts`.

## Build, test, run
- `npm test`: Node tests, then `cargo test`.
- `app/bundle.sh`: builds `app/target/Managr.app` (bundle id `dev.irrg.managr`), signed so permissions survive rebuilds, and installs it as `/Applications/Managr.app`: on macOS 27 the menu bar only fully handles apps run from Applications. Release builds take minutes because of QuickJS.
- Relaunch: `pkill -x managr; sleep 2; open -g --stdout /tmp/managr.log --stderr /tmp/managr.log /Applications/Managr.app`. Launch through `open`: running the binary directly loses Accessibility. Keep `-g`: a plain `open` brings Managr to the front, and killing it later hands the front to another app that the freshly started Rift won't follow to its space.
- Permissions the app asks for: Accessibility (window engine; checked only at launch, so relaunch after granting), Automation per app (needs `NSAppleEventsUsageDescription`, otherwise macOS denies without asking), and Calendars.
- Settings you edit live in `~/.config/managr/settings.json`, one block per mod: `rail`, `popover`, `windows` (spaces and pinned apps), and any mod's own. Preferences › Mods edits it, and changes apply within a second. `state.json` holds only what Managr tracks itself (app order, last space per app). `rift.toml` is generated from the settings.

## Working here
- Commit only when Robb says "Commit". Then commit and push `main`. Use Conventional Commits.
- Robb tests the UI by hand. Don't drive it with automation without asking, and say what you haven't seen on screen.
- SIP stays on.
- GPL projects in `~/src/ref` (AltTab, DockDoor and others) are for ideas only. Never copy their code.
- Don't change Robb's system settings (`defaults write`, TCC and similar). Tell him the command instead.
