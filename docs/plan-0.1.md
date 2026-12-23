# Managr 0.1

What 0.1 has to be: something another person can install, use every day
without spaces or a window manager (0029), and extend with mods written by an
AI agent. It is also the demo for proposing mod hooks to Thaw (the menu
bar manager waits on branch `menubar-manager`, 0027).

Each step is a subagent's whole loop: implement, `npm test`, `bundle.sh`,
relaunch, check the logs, commit, then a separate reviewer. One at a
time, in order: they share files. Tick items when they land.


**Work items live in Linear** (team MAN, project "Managr 0.1"); each open item below names its issue. This file keeps the story; mention `MAN-<n>` in commits.

## 1. A Dock-only rail, with sections of mods (0028, 0029)

0.1 ships without spaces (0029): the embedded Rift, the spaces mod and
tiling wait on branch `spaces`. The rail shows that mods live inside mods,
so that adding Rift in 0.2 means only placing a mod in the rail.

- [x] In the fork, split Rift's Accessibility layer (`sys`, window
      discovery) into a crate of its own, `rift-sys`; Managr depends on
      it alone, never on the engine. Nothing of Rift runs. (`crates/rift-sys`:
      axuielement, observer, accessibility, running apps and launch
      observation, WindowServerId.)
- [x] Managr's own window reader on `rift-sys`: standard windows per app
      (title, frame, window id), live through observers, focus one.
      (`windows.rs`; `windows()`, `raiseWindow()`.)
- [x] A spaces provider contract, kept as the hook for 0.2: `"provides":
      "spaces"`, `provider()`, `request("spaces", verb, args)` handed to the
      provider's `nextRequest()`; only it shares `spaces.*`; `needs` hides
      settings without one. With no provider on, the rail is a Dock and
      nothing shows spaces.
- [x] Strip spaces, tiling and the embedded Rift from main (0029): `wm.rs`,
      Rift's recovery helper, the spaces mod, `rift.toml` generation, gaps
      and `setGaps`, the managed switch, tile rules, last space per app,
      the engine's verbs, `windowEngineStatus`, the `windows` mod's
      `spaces` and `all_spaces`, the `rift-wm` and `rift-client`
      dependencies. Dock badges read through `rift-sys`.
- [x] Docs: CLAUDE.md, the mod spec, README (Accessibility is for reading
      windows and Dock badges, not a window manager), NOTICE.
- [x] User-defined sections: a section is any mod, embedded with props
      (`Mod()`), listed in the rail's settings in order. An apps list is
      the `apps` mod with a filter (pinned, here, running, or bundle ids);
      items are mods; a future Rift spaces strip is just another mod in a
      section. The rail itself needs no change for it: no section is
      special, and the built-in sections become the default list.
      (`rail.sections`, 0030: `{ apps, running }`, `{ items }`, `{ mod,
      props }`; `length` in mod.json; the default built from
      `windows.pinned`, `pinned_size` and `items`; storeys dropped.)
- [x] Adding and removing sections from the rail itself: a right-click
      menu outside the apps (a line, a section's empty space, an item),
      in the app menu's pop-up: Add Section (an empty `{ apps: [] }` after
      the section clicked, never after items), Remove Section (an apps
      section that isn't the running one). An empty apps section is a drop
      zone an icon long. The first edit writes the default out as
      `sections`, exactly as shown. (`sectionMenu`, `defaultSections` in
      rail.js; `sectionItems` in the app menu.)

## 2. Mods that are apps of their own

Desk showed a mod needn't belong to an app icon, but nothing could launch
it except Managr's menu bar item.

- [x] MAN-1: Launchable mods (`"launch": true`) install their app (today's
      `Tiles/` clone, signed) into `~/Applications/Managr/`, a real app,
      not a symlink, so Spotlight, Raycast and Finder find it.
      (`launchable.rs`, 0035: the tile's own app moved there, with the
      mod's title and its Lucide icon drawn into an .icns; kept in step
      every few seconds, made, updated, and moved to the Trash when the mod
      is off, removed or not launchable; only apps marked as Managr's are
      touched. Opened alone, it shows its mod and starts Managr first.)
- [x] MAN-1: `managr://open/<mod>` for Shortcuts and launchers. (`open_url.rs`:
      that verb only, plain names, launchable mods that are on; anything
      else refused with a log line; also `managr open <mod>`.)
- [x] MAN-1: Pin a mod's app in the rail like any app: running dot, ⌘-Tab, its
      own icon; Preferences › Mods › Keep in Rail. (By its tile's bundle id,
      as any app; Keep in Rail picks the section the app menu would.)
- [x] MAN-1: Retire Desk; the Wi-Fi panel is the example (the Rift panel, in 0.2).

## 3. Writing mods with an AI agent (herdr's way)

- [x] On every start, Managr writes `AGENTS.md` (from `mods/README.md`)
      and the type files into the mods folder; it never touches
      `AGENTS.local.md`, the person's own notes. A `CLAUDE.md` points at
      `AGENTS.md`. The guide names where things live (since 0034, all in
      `~/.config/managr/`, below). (`mods/folder.rs`;
      `gpui-kit.d.ts` generated from Managr's own component catalog,
      `managr.d.ts` from `declarations.rs`; `CLAUDE.md` only when there's
      none of the person's.)
- [x] Everything of the person's in one folder, `~/.config/managr/`:
      settings, state, `mods/`, `storage/`, and the guide (`AGENTS.md`,
      `CLAUDE.md`, the type files) beside them, so an agent opened there sees
      it all. Application Support keeps only plumbing. The old mods folder
      and storage move over once on start; links are never followed or
      moved. (0034, `paths.rs`; skill mark 4.)
- [x] A mod that fails to load gets `<mod>.error` beside it, cleared when
      it loads. (Also while its view throws drawing. Not yet: a hot reload
      that fails to compile, which herdr-shell only logs.)
- [x] `Managr check <folder>`: loads and renders the mod once, checks
      `mod.json` and capabilities, exits nonzero with the error. (`check.rs`;
      `checking()` and default-deny stubs keep it from the world; `--place`,
      `--props`. Every built-in mod passes.)
- [x] A `managr` link on PATH (as herdr's `install_cli_link`), opt-in:
      Preferences makes `~/.local/bin/managr` on a click, never replaces a
      file of yours or a link elsewhere without asking, and shows the line
      for ~/.zshrc when `~/.local/bin` isn't on PATH. (`install.rs`)
- [x] `Managr shot [file.png]`: the rail and any open card, as a PNG,
      without Screen Recording. (`shot.rs`: GPUI renders Managr's own
      windows to images, composed as on screen; `--mod`; over `bus.sock`,
      answered only for Managr's own signed program, which writes the file.
      Tiles aren't in it.)
- [x] `Managr --skill`: prints the guide (compiled in, like `herdr-app --skill`;
      `app/src/SKILL.md`).
- [x] A `managr` Agent Skill that triggers on rail, mods and Managr and points
      at `Managr --skill`. Managr offers to install it (Preferences or
      onboarding), never quietly. (`app/skill/SKILL.md`, marked as Managr's;
      Preferences installs and updates it, asking before replacing one that
      isn't Managr's.)
- [x] herdr's guide absorbed at the pinned `rev`: a sync script copies the
      sections true for Managr too (UI, elements, a mod's code, reload,
      checking) verbatim, each headed by a short Managr override; a test fails
      if the `rev` moved without a re-sync. `gpui-kit.d.ts` ships as herdr's;
      Managr's `.d.ts` is generated from `declarations.rs`.
      (`scripts/sync-herdr-guide` into `mods/guide/from-herdr.md`, appended
      to AGENTS.md; `test/herdr-guide.test.js`.)
- [x] Preferences › Mods › New Mod with AI…: makes the folder and copies
      a starter prompt; says the mod gets only what it declares.
      (`new_mod.rs`, scaffold in `app/scaffold/`, which `managr check` passes;
      the same page installs the skill and the command.)
- [x] The mod spec documents embedding as a first-class thing a mod you
      add can do: the `Mod()` call, the props passed to the embedded mod,
      and the rule that a switched-off mod doesn't load (it draws nothing
      and its shared values clear). (Section 8b, with step 1's sections.)

Gaps the AI loop found:

- [ ] MAN-7: No time-zone fact: mods hand-roll DST, e.g. a `zoneTime(zone, at)`
      from macOS's tz database.
- [ ] MAN-8: Mods you add can't write the clipboard: consider a `clipboard`
      capability.
- [ ] MAN-9: `networkRates()` is one counter for every caller ("since the last
      call by any mod"), so two mods polling it split each other's
      intervals; the Wi-Fi agent worked around it by sharing one history
      between its copies through `share()`. Consider rates kept per caller,
      or a short history kept by Managr.
- [ ] MAN-10: `managr check` renders only what a mod draws before its first read
      (`checking()` skips the reads), so the agent never saw its card with
      data until `managr shot`. Consider fixtures for the network facts in
      a check (`--props` covers only props).

## 4. The Wi-Fi panel, written with step 3's tools only

A fresh agent, given one sentence and the mods folder. Where it gets
stuck is what step 3 still needs.

- [x] Network name (Location, asked only then), signal and noise, channel
      and band, local IP and router, up/down rates with a short history.
      (Written by an agent as a mod of Robb's, then brought into core as
      the built-in `wifi`: a rail item, its card and a tile; pure logic in
      `wifi.js`; one bar per sample across the minute; Copy for the local
      IP. Not in the default rail: add `wifi` to the rail's `items`.)
- [x] Public IP, hidden until asked: one request per click to a fixed
      service (Cloudflare's `1.1.1.1/cdn-cgi/trace`), shown until hidden
      or the network changes, never saved. `publicIP()` behind a
      `publicIP` capability; a decision record and a security review.
- [x] MAN-1: Launchable and pinnable (step 2).

## 5. Installable by someone else

- [x] Built-in mods must not be written to at runtime: herdr's runtime
      writes `gpui-kit.d.ts` and `jsconfig.json` into every mod folder it
      loads, including those inside the signed app, which breaks the seal
      (`codesign --verify --deep --strict` fails after any launch). Blocks
      notarization. (0032: bundle.sh writes them before signing, as the
      runtime would, so a load writes nothing; `check` checks a copy of a
      mod inside an app; tiles find Managr.app's built-ins from their
      Info.plist, not the repo path compiled in.)
- [ ] MAN-2: Developer ID signing and notarization; helpers signed at build time.
- [ ] MAN-3: A release on GitHub (zip or DMG) and a README that starts there,
      with a Permissions section: Managr's grants and what each is for;
      mods you add ask for their own and get nothing they haven't
      declared (0021, 0022).
- [ ] MAN-4: First-run onboarding in the rail: permissions with their reasons,
      hiding the Dock, which edge.
- [ ] MAN-5: The design doc's architecture brought up to date (no AeroSpace,
      no embedded Rift, the permission model).

## 6. Bugs found in everyday use

- [x] MAN-6: The rail's check for tile windows matches `dev.irrg.managr`, but
      tiles run as `dev.irrg.managr.tile.<id>`: they may show as ordinary
      apps (found in review, unconfirmed). (Confirmed: they showed as apps
      with a generic icon. A tile is an app now: every tile app carries
      its mod's icon, and the rail keeps it by its bundle id like any app;
      the Managr check is only for a tile that had to run as Managr itself.)
- [x] Preferences › Mods › Remove, for mods you made (copies keep Use
      Built-in): asks once, moves the folder and its helper apps
      (`brokers/`, `Tiles/`) to the Trash, and takes it out of the rail's
      `items` and `sections`. (`remove_mod` in mods/manifest.rs.)
- [ ] New bugs go straight into Linear (team MAN), not here.

## Not in 0.1

- MAN-18: Spaces (0.2, 0029; the old work is on branch `spaces`): a `rift` host
  module behind a capability (connect to a running Rift over its Mach
  IPC, query workspaces, switch space, move a window, focus, subscribe to
  events; fails plainly when Rift isn't running), and the Rift mod, a
  spaces provider placed in a rail section: the spaces strip, plus a
  launchable panel, publishing the current space through `share()`. Its
  README gives the rift.toml settings to use.
- MAN-19: The upstream PR draft for Rift's 70% floating shrink (8cca4a8, dc6f1fa),
  when Robb says: shown to Robb first, never posted without asking.
- MAN-20: The menu bar manager and a Thaw integration (0.2), the Dock companion
  surface, the world clock, popovers moving to the click, other spaces
  providers.
- MAN-21: A TabTab-style switcher, as a mod of its own (0031): a summoned list of
  every window and tab, signals first, with search, built from the same
  section mods the rail uses. Branch `wide-mode` (ad47c6a) is the head
  start: the rail's old names-beside-icons layout. It includes a spike on
  seeing full-screen windows and windows on other Spaces, read-only,
  through rift-sys's remote token.
- MAN-22: Raycast-style search from mods: mods offering results to a search.
