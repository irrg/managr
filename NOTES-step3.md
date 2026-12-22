# Step 3, part one: check, .error, --skill, AGENTS.md

What this branch built, and what the mod spec (`mods/README.md`), the plan and
CLAUDE.md should say about it. Fold in, then delete this file.

## What's built

- `managr check <mod folder> [--place rail|popover|tile|surface] [--props <json>]`
  (`app/src/check.rs`). The executable is
  `/Applications/Managr.app/Contents/MacOS/managr`; there's no link on PATH yet.
  1. Checks `mod.json` by `mods::problems` (`app/src/mods/manifest.rs`): object,
     known fields only (a typo like `lauch` is named), `spec` a string and not
     newer than `SPEC`, `title` and `icon` non-empty strings, `icon` a Lucide icon
     Managr ships, `card`/`launch`/`fixed`/`host`/`service` booleans, `tile`
     `{width, height}` ≥ 200, `provides` one of `KINDS`, `writes` and `stack` lists
     of names, `surface` field types, each setting's `type`/`default`/`title`
     (`options` for a choice), and `capabilities`: known names (`privileged::NAMES`
     or `automation:<id>`), and for a mod outside the built-in folder a `why` on
     each. A JSON syntax error gives `mod.json:<line>:<col>`. `main.js` must exist
     unless it's a stack or service (those pass after `mod.json`).
  2. Warns (doesn't fail) on quoted hex colours in `main.js`, with the line.
  3. Loads the mod on herdr's runtime with the `managr` module and renders it
     once in a hidden window (`ShellRuntime::check`, as herdr's own check: builds
     the description and materializes eager elements; no layout, paint, later
     async states, or embedded `Mod()`s). Errors come as herdr gives them:
     message, then `at …/main.js:5:3`.
  4. Exit 0 and `check passed: <folder>` on stdout; else 1 with the errors and
     `check failed: <folder>` on stderr; 2 for a bad command line.
  - Props: a launchable mod is checked as a tile, others as a popover card;
    `--place` and `--props` change that (the popover host needs
    `--props '{"name": "Music"}'`, for example). Every built-in mod passes.
- A check is kept from the world:
  - `checking()` in the `managr` module: true in a check, false in Managr.
    Declared and registered together.
  - Default-deny: in a check every `managr` function is replaced except a short
    allowlist of facts that ask no permission and write nothing (`CHECK_SAFE` in
    `app/src/mods/host/mod.rs`: props, theme, screens, pointer, surface, modTitle,
    hasIcon, appName, apps, tileOf, windows, openSurfaceKey, checkSettings). Reads of Managr's state answer as a fresh
    Managr would without reading it: `settings()` is the schema's defaults (the
    file isn't read), `modEnabled` true, `appOrder`/`tiles`/`signals`/`modList`
    /`agents` empty (agents() would start herdr-core's client process),
    `shared`/`provider`/`route`/`frontWindow`/`appIcon`/`wifiInfo`/
    `networkRates` null. Everything
    else (appleScript, tabs, events, windowImage, wifiName, raiseWindow,
    openSurface, setFrame, setSetting, request, share, quit, Preferences'
    functions…) returns null (a resolved promise for async ones) and prints
    `check: <name>() does nothing during a check` to stderr.
  - `Mod()` draws nothing during a check (an embedded mod would load with the
    live module); check each embedded mod on its own.
  - herdr's runtime writes `gpui-kit.d.ts` and `jsconfig.json` into the
    checked folder on load, as it does in Managr; nothing else is written.
  - A check that hasn't finished in 20 seconds fails (a mod that loops).
  - Storage is a throwaway file in the temp folder, removed after. The check
    path runs before migrations and the guide writing, so it touches nothing in
    `~/.config/managr` or Application Support (a test runs it with an empty HOME
    and asserts nothing appears), starts no helper and asks for no permission.
- `<name>.error` (`app/src/mods/folder.rs`, called from `Mods::load`): for a mod
  in your mods folder only (never Preferences, never a built-in), a failed load
  writes `<mods folder>/<name>.error` with the message; a clean load removes it.
  Each loaded copy is then polled once a second for `ScriptView::build_error`
  (its view threw while drawing): written when that starts, removed when it
  stops. The file says the last failure any copy reported. Not covered: a hot
  reload that fails to compile (herdr-shell keeps the old view and only logs it;
  the log and `managr check` have it).
- `managr --skill` prints `app/src/SKILL.md` (compiled in).
- On every start (not tiles, brokers, `check` or `signal`), Managr writes into
  `~/Library/Application Support/Managr/mods/`, creating it if needed:
  - `AGENTS.md`: the bundled `mods/README.md` under a comment saying it's
    rewritten on every start and that your notes belong in `AGENTS.local.md`,
    which Managr never touches.
  - `CLAUDE.md` ("Read AGENTS.md (and AGENTS.local.md if present)."), only when
    there's none or its first line is Managr's mark (`folder::CLAUDE_MARK`). A
    link named CLAUDE.md is never Managr's.
  - `gpui-kit.d.ts`: generated at start by `herdr_shell::type_declarations` from
    Managr's own component catalog, so it always matches the pinned rev (the
    repo's `herdr-mod/managr-inbox/gpui-kit.d.ts` is gpui-shell 0.7.1, an older
    copy). And `managr.d.ts` from `declarations.rs` (Preferences-only functions
    left out).
- Writes stay in the folder: plain names only (no `/`, `.`, `..`), written to a
  fresh temporary file (`O_NOFOLLOW`, `create_new`) and renamed into place, so a
  link at the name is replaced, never followed; removing removes a link, not its
  target.

## For mods/README.md

- Section 4 table: `checking()` → `boolean`: true while `managr check` loads the
  mod; skip side effects with `if (checking()) return;`. During a check, verbs
  that act do nothing and warn, settings() gives the defaults.
- Section 9 (Testing), replace "To try a mod… load errors appear there" with:
  run `/Applications/Managr.app/Contents/MacOS/managr check <folder>` after every
  change (what it checks and doesn't, `--place`, `--props`); in the running app a
  mod of yours that fails to load or throws while drawing gets `<name>.error` in
  the mods folder, removed once it loads cleanly.
- Section 11 (Checklist): first item "`managr check <folder>` passes, and there's
  no `<name>.error`".
- Section 1: the mods folder also holds `AGENTS.md`, `CLAUDE.md`,
  `gpui-kit.d.ts` and `managr.d.ts`, rewritten on every start, and your own
  `AGENTS.local.md`.
- Changes table: 0.6 "later, adds only: `checking()`".

## For CLAUDE.md

- Layout: `check.rs` is `managr check`; `mods/folder.rs` writes the mods
  folder's `.error` files and guide; `SKILL.md` is `managr --skill`.
- Build, test, run: `cargo test` includes `app/tests/check.rs`, which runs the
  built binary's `check` against `app/tests/fixtures/` (needs a window server,
  as `npm test` already does on the Mac).
- Mods: before calling a mod change done, `managr check` it (the installed
  app's binary, or `app/target/debug/managr check mods/<name>`).

## For the plan (step 3)

- Done: AGENTS.md and type files on every start, `.error`, `check`, `--skill`.
- Still to do from this: a `managr` link on PATH (as herdr's `install_cli_link`);
  the Agent Skill that points at `managr --skill`; the guide sync from herdr.
- Asked-for `length` isn't a mod.json field anywhere in the spec or code, so
  there's no rule for it.
