# 0024. Describer mods: plain JS, in a bare context of their own

2026-12-20. Accepted.

## Decision

A mod can describe menu bar items: its mod.json lists their bundle ids
(`describes`) and its `describe.js` exports `describe(item)`, answering
`{ name?, state?, icon? }` or null. The Menu Bar mod asks through
`describeItems(items)` on each read and shows the answers in the band
(narrow tag, wide row) and the card. The first describer by name that
names an item answers. `onedrive-status` is the built-in one.

Managr runs each describer in a QuickJS context of its own (the engine
herdr-shell uses, `app/src/mods/describers.rs`), not in the mods'
runtime: no `managr` module, no imports, no files. Each call has 20 ms;
a describer that runs over is off until its files change, and one that
throws loses that answer. Both are logged once.

## Why

Many apps put words in their menu bar item that are too long for the
band ("Backed up and synced"). A few lines of JS per app fix that,
without a capability, a view, or a change to the Menu Bar mod.

Herdr's runtime loads a mod as a view, with the host module and its
folder; it has no way to load a bare module and call it, nor to stop a
call that loops. A context of its own does both: QuickJS's interrupt
handler stops a slow call, and with no module loader nothing can be
imported. Handing sources to the Menu Bar mod to `eval` would run them
with its capabilities and without a time limit.

## Considered

- **Sources evaluated in the Menu Bar mod**: no time limit, and its
  capabilities.
- **Each describer in its own mod runtime**: a full runtime per small
  function, and still no time limit.

## Costs

- A second, small QuickJS runtime in Managr (memory capped at 32 MB),
  and a direct dependency on quickjs-jit, kept at herdr-shell's rev.
- Calls are synchronous on the main thread: 20 ms per item at worst.
