# 0024. Describer mods: plain JS, in a bare runtime of their own

Status: parked on branch menubar-manager, removed from main 2026-12-22, see 0027.

2026-12-20. Accepted.

## Decision

A mod can describe menu bar items: its mod.json lists their bundle ids
(`describes`) and its `describe.js` exports `describe(item)`, answering
`{ name?, state?, icon? }` or null. `describes` names bundle ids: a
bare `*`, a glob without a vendor's own prefix, or any glob over
`com.apple.` is refused. The Menu Bar mod asks through
`describeItems(items)` on each read and shows the answers in the band
(narrow tag, wide row) and the card. The first describer by name that
names an item answers. `onedrive-status` is the built-in one.

Managr runs each describer in a QuickJS runtime of its own (the engine
herdr-shell uses, `app/src/mods/describers.rs`), on a thread of its own,
not in the mods' runtime: no `managr` module, no imports, no files, its
own 8 MB of memory and its own stack limit. Each call has 20 ms, and the
jobs it leaves (promises, finalizers) run within them; `describeItems`
waits 50 ms at most for all answers. A describer that runs over, whether
or not it then answers, is off until its files change; one that throws
loses that answer. Both are logged once.

QuickJS's interrupt fires only between JS steps: a built-in can loop in
C for hours (`Array.prototype.lastIndexOf.call({ length: 2 ** 40 })`).
Such a thread can't be stopped, so Managr lets go of it: the describer
is off, and while that thread still runs it stays off even if saved
again, so each describer leaves at most one behind; with four left
behind in all (renamed copies included), no describer starts until
Managr restarts. Describers still loading get 10 ms of the 50 and answer
null until they've loaded, so a slow one can't use up another's time.

## Why

Many apps put words in their menu bar item that are too long for the
band ("Backed up and synced"). A few lines of JS per app fix that,
without a capability, a view, or a change to the Menu Bar mod.

Herdr's runtime loads a mod as a view, with the host module and its
folder; it has no way to load a bare module and call it, nor to stop a
call that loops. A runtime of its own on a thread of its own does
both: QuickJS's interrupt handler stops a slow JS loop, the caller's
deadline covers a stuck built-in, and with no module loader nothing can
be imported. A runtime each (not a context each in one runtime) keeps
one describer's memory, and its leftover jobs, from another's. Handing sources to the Menu Bar mod to `eval` would run them
with its capabilities and without a time limit.

## Considered

- **Sources evaluated in the Menu Bar mod**: no time limit, and its
  capabilities.
- **Each describer in its own mod runtime**: a full runtime per small
  function, and still no time limit.

## Costs

- A small QuickJS runtime and a thread per describer that's on (memory
  capped at 8 MB each), and a direct dependency on quickjs-jit, kept at
  herdr-shell's rev.
- A describer stuck in a built-in keeps a core busy until Managr quits
  (four at most). Only a helper process could be stopped outright.
- `describeItems` blocks its caller up to 50 ms; a describer still
  loading answers null until it has.
