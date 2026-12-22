# Managr 0.1

What 0.1 has to be: something another person can install, use every day
without spaces or a window manager, and extend with mods written by an
AI agent. It is also the demo for proposing mod hooks to Thaw (the menu
bar manager waits on branch `menubar-manager`, 0027).

Each step is a subagent's whole loop: implement, `npm test`, `bundle.sh`,
relaunch, check the logs, commit, then a separate reviewer. One at a
time, in order: they share files. Tick items when they land.

## 1. Rift becomes optional (0028)

- [x] In the fork, split Rift's Accessibility layer (`sys`, window
      discovery) into a crate of its own, `rift-sys`; Managr depends on
      it alone, never on the engine. Nothing of Rift runs. (`crates/rift-sys`:
      axuielement, observer, accessibility, running apps and launch
      observation, WindowServerId; `rift-wm` re-exports them. Rift's
      inventory selection stays in its app actor; the reader has its own.
      Managr still depends on `rift-wm` too until the strip below.)
- [x] Managr's own window reader on `rift-sys`: standard windows per app
      (title, frame, window id), live through observers, focus one.
      (`windows.rs`; `windows()`, `raiseWindow()`.)
- [x] The rail's "here" apps come from a provider, by default the running
      apps with windows. Window cards and last-space-per-app read the
      provider too. (`spaces.current`, shared by the spaces mod from
      embedded Rift for now; cards and the app menu use `spaces()` while
      Rift answers, the reader when it doesn't; since, the provider's
      `spaces.current` only.)
- [x] A spaces provider contract: `"provides": "spaces"`, `provider()`,
      `request("spaces", verb, args)` handed to the provider's
      `nextRequest()`; only it shares `spaces.*`. The spaces mod is the
      provider; the rail, apps, cards and the app menu ask it, and the
      engine's calls are its alone. With no provider on, the rail is a Dock
      and nothing shows spaces: no strip, menu items, window notes, menu bar
      spaces, or space settings in Preferences (`needs`). (0.1 ships without
      spaces.)
- [ ] Only after Robb has tried real Rift with the Rift mod: strip tiling
      and the embedded Rift: `wm.rs`, the generated
      `rift.toml`, gaps and `setGaps`, the managed switch, the tile rules,
      `rift-wm` and `rift-client` path deps, Rift's recovery helper, the fork's
      embedding commits. Dock badges move to `rift-sys`.
- [ ] A `rift` host module, behind a capability: connect to a running
      Rift, query workspaces, switch space, move a window, focus,
      subscribe to events. Fails plainly when Rift isn't running.
- [ ] The Rift mod: the spaces strip as a rail item, plus a launchable
      panel; publishes the current space through `share()`. Its README
      gives the rift.toml settings to use.
- [ ] Later, when Robb says: an upstream PR draft for the 70% floating
      shrink (8cca4a8, dc6f1fa), shown to Robb first, never posted without
      asking.
- [ ] Docs: CLAUDE.md, the mod spec, README's permissions (Accessibility
      is for reading windows and Dock badges, no longer a window manager).

## 2. Mods that are apps of their own

Desk shows a mod needn't belong to an app icon, but nothing can launch it
except Managr's menu bar item.

- [ ] Launchable mods (`"launch": true`) install their app (today's
      `Tiles/` clone, signed) into `~/Applications/Managr/`, a real app,
      not a symlink, so Spotlight, Raycast and Finder find it.
- [ ] `managr://open/<mod>` for Shortcuts and launchers.
- [ ] Pin a mod's app in the rail like any app: running dot, ⌘-Tab, its
      own icon; Preferences › Mods › Pin to Rail.
- [ ] Retire Desk; the Rift panel and the Wi-Fi panel are the examples.

## 3. Writing mods with an AI agent (herdr's way)

- [ ] On every start, Managr writes `AGENTS.md` (from `mods/README.md`)
      and the type files into the mods folder; it never touches
      `AGENTS.local.md`, the person's own notes. A `CLAUDE.md` points at
      `AGENTS.md`. The guide names both homes: settings in
      `~/.config/managr/`, mods in Application Support.
- [ ] A mod that fails to load gets `<mod>.error` beside it, cleared when
      it loads.
- [ ] `Managr check <folder>`: loads and renders the mod once, checks
      `mod.json` and capabilities, exits nonzero with the error.
- [ ] `Managr shot [file.png]`: the rail and any open card, as a PNG,
      without Screen Recording.
- [ ] `Managr --skill`: prints the guide (compiled in, like `herdr-app --skill`).
- [ ] A `managr` Agent Skill that triggers on rail, mods and Managr and points
      at `Managr --skill`. Managr offers to install it (Preferences or
      onboarding), never quietly.
- [ ] herdr's guide absorbed at the pinned `rev`: a sync script copies the
      sections true for Managr too (UI, elements, a mod's code, reload,
      checking) verbatim, each headed by a short Managr override; a test fails
      if the `rev` moved without a re-sync. `gpui-kit.d.ts` ships as herdr's;
      Managr's `.d.ts` is generated from `declarations.rs`.
- [ ] Preferences › Mods › New Mod with AI…: makes the folder and copies
      a starter prompt; says the mod gets only what it declares.

## 4. The Wi-Fi panel, written with step 3's tools only

A fresh agent, given one sentence and the mods folder. Where it gets
stuck is what step 3 still needs.

- [ ] Network name (Location, asked only then), signal and noise, channel
      and band, local IP and router, up/down rates with a short history.
- [ ] Public IP, hidden until asked: one request per click to a fixed
      service (Cloudflare's `1.1.1.1/cdn-cgi/trace`), shown until hidden
      or the network changes, never saved. `publicIP()` behind a
      `publicIP` capability; a decision record and a security review.
- [ ] Launchable and pinnable (step 2).

## 5. Installable by someone else

- [ ] Developer ID signing and notarization; helpers signed at build time.
- [ ] A release on GitHub (zip or DMG) and a README that starts there,
      with a Permissions section: Managr's grants and what each is for;
      mods you add ask for their own and get nothing they haven't
      declared (0021, 0022).
- [ ] First-run onboarding in the rail: permissions with their reasons,
      hiding the Dock, which edge.
- [ ] The design doc's architecture brought up to date (no AeroSpace,
      no embedded Rift, the permission model).

## 6. Bugs found in everyday use

- [ ] The rail's check for tile windows matches `dev.irrg.managr`, but
      tiles run as `dev.irrg.managr.tile.<id>`: they may show as ordinary
      apps (found in review, unconfirmed).
- [ ] (add as they come)

## Not in 0.1

The menu bar manager and a Thaw integration (0.2), the Dock companion
surface, the world clock, popovers moving to the click, other spaces
providers.
