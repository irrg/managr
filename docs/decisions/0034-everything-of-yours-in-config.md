# 0034. Everything of yours is in ~/.config/managr

2026-12-23. Accepted. Moves what 0016 and step 3 of the plan put in
Application Support.

## Decision

Everything that's yours, or describes your setup, is in one real folder,
`~/.config/managr/`:

- `settings.json` and `state.json`, as before;
- `mods/`, your mods (they were in Application Support/Managr/mods);
- the guide Managr rewrites on every start, `AGENTS.md` and `CLAUDE.md`
  (each only while it's Managr's, marked on its first line: one of yours
  in a versioned folder is left alone), `gpui-kit.d.ts` and `managr.d.ts`, at the top
  of the folder rather than inside `mods/`, so an agent opened in
  `~/.config/managr` sees the guide, the settings and the mods together;
- your own `AGENTS.local.md`, which Managr never writes;
- `storage/`, what mods save, with a README saying it's Managr's to write
  (it was Application Support/Managr/storage).

`~/Library/Application Support/Managr/` keeps only plumbing: helper apps
(`brokers/`, `Tiles/`), the bus socket, locks and caches. The guide doesn't
mention it.

On start Managr moves the old mods folder and storage over once
(`paths.rs`): mod folders only when the new `mods/` has none (with mods
in both, nothing moves and a warning names both), storage files the same
way, by rename only. A marker in the new folder while it moves lets a
move cut short (a crash, a failed rename) go on at the next start. It removes Managr's own files from the old folder
(the guide, a marked `CLAUDE.md`, `.error` files), moves an
`AGENTS.local.md` if there's none in the new folder, and leaves anything
else, and the folder with it. Links are never followed or moved, only
logged.

## Why

One folder is easy to find, back up, version or hand to an agent, and
it's where command-line people look. Application Support suits what
isn't theirs: Spotlight skips hidden folders like `~/.config`, so helper
apps must stay where Launch Services finds them, and signed bundles and
sockets don't belong in a folder that may be synced or under version
control (a sync rewrites bundles and breaks their seals; a socket can't
be synced).

No symlink from the old place to the new: a link is one more thing to
check on every write (Managr refuses to write through links), and two
paths for one folder make the trust rules harder to state.

## Costs

- A dotfile manager that links `~/.config/managr` (or `~/.config`)
  elsewhere keeps working: Managr resolves the link once and treats the
  real folder as the root. Links inside it (a linked `mods/` or
  `storage/`) are read but never written through: New Mod, Edit a Copy,
  Use Built-in, Remove and `.error` files refuse, and mods' storage goes to a temporary folder,
  said in the log.
- Nothing in your folder is ever built in or Managr: built-ins come only
  from the signed app (0032) or the repo a build ran from, never from
  under `~/.config/managr`, and the sockets refuse a Managr.app there.
- If the move can't rename (the new folder on another disk), it logs and
  leaves the mods where they were; Managr then uses the new folder.
