# 0045. Each mod's shared data lives under its own name

2026-12-25. Accepted. Linear MAN-40. Builds on 0043 and 0044; closes the
"unnamespaced `share()` writes" left open there.

## Decision

`share(key, value)` writes, in this order (`share_rule` in
`app/src/mods/host/windows.rs`):

1. **A built-in drawn inside a mod of yours (capped) shares nothing**:
   its writes are dropped (logged once), not thrown, so its code goes on
   (a capped `apps` section still opens its card and menu right after
   sharing `lit`; its drag doesn't cross groups).
2. **A provider's keys (`spaces.*`)**: only the switched-on provider of
   that kind (`"provides": "spaces"` in its mod.json), as before.
3. **The rail's keys** (`RAIL_KEYS`): only Managr's own mods, trusted now,
   and only the built-ins listed as writing each:

   | Key | Written by |
   | --- | --- |
   | `rail.frame` | `rail` |
   | `lit` | `rail`, `apps`; cleared by `popover`, `app-menu`, `preferences` |
   | `app-drag`, `app-drop` | `apps` |

4. **Every other key**: only under the mod's own name, `<name>` or
   `<name>.…` (`wifi.history`). A name with a dot in it (a folder called
   `wifi.history`, which mod names allow) owns no keys, nor reads any
   without `shared`: it would reach into another mod's. Built-ins too: a test reads every
   `share()` in the built-ins' JS and holds them to this.

A refused value throws, saying why. A refused clear (`null`) does
nothing, as a non-provider's clear of `spaces.current` already did.

**Your copy of a built-in** (a mod you add with its name, Edit a Copy)
owns that name's keys (step 4), but the rail's keys stay Managr's: its
writes of the rail's keys its built-in writes are **dropped**, logged
once, instead of throwing, so the copy keeps running. Copies of the rail
and of `apps` don't light the item whose card is open; a copy of the rail
doesn't tell setup's card where it is (`rail.frame`), so the card stays
where it opened. A copy listed as a key's writer may still clear it
(`null`): your copy of the popover or app menu unlights the app as it
closes, which only takes a highlight away.

**One exception: your copy of `apps` writes `app-drag` and `app-drop`.**
Dragging an app between groups is the copy talking to itself (every app
group is the copy once there is one): the source group shares the drag,
the group under the pointer shares the drop, the source reads it on
release. Without both keys the drag doesn't work at all. Who else reads
them: the rail (stays shown while `app-drag` is set) and the drag ghost
(draws the dragged icon, and Remove once it's out). A forged value makes
the rail stay out or a ghost icon follow the pointer; nothing it reads
writes a setting or acts for you. The narrowest rule that keeps the drag:
the name `apps`, not capped, those two keys only; not `lit`, not
`rail.frame`, not for any other mod you add. Moving kept apps still needs
`managrSettings`, as since 0043.

**Reading** is unchanged but for one line: without `shared`, a mod reads
the rail's keys, providers' keys, keys under its own name and keys nobody
shares (before: "keys it shared last itself", which is now the same).

**`managr check`** applies the same rule to `share()` as for a mod you add
of that name (a built-in's own rail writes are dropped, as for a copy),
and refuses `shared(key)` of another mod's key without `shared`.

## Why

Any mod you add could set the rail's keys: light an app, fake a drag in
flight, or move setup's card (`rail.frame`) under a window of its own, and
overwrite another mod's values (`wifi.history`), which that mod then
reads as its own. Names already identify mods; keying their data by name
makes "who wrote this" a fact of the key.

## Considered

- **Renaming the drag keys under `apps.`** so the name rule alone covers a
  copy. Equivalent for the copy, but renames public keys mods you add may
  read, for the same result as one listed exception.
- **Letting a copy write every rail key its built-in writes.** Keeps
  copies of the rail fully working (lit items, setup's card placement),
  but `rail.frame` places an approval card (setup), which a mod you add
  shouldn't steer. Robb's call if copies of the rail matter more.
- **Throwing for copies too.** Simpler, but a copy of the rail would fail
  on its first frame (it shares `rail.frame` as it places itself).
- **Silently dropping every refused write.** Kind to mods, but authors
  wouldn't learn why a value never arrives; `managr check` and the error
  say so instead.

## Costs

- Breaks mods you add that share keys outside their name (spec 0.6's
  Changes); `managr check` finds them.
- Copies of the rail and `apps` lose the lit item; a copy of the rail
  loses setup's card placement beside it. In your copy of the rail, the
  built-in `apps` runs capped (0044): its cards and menus open, but a drag
  between its groups doesn't (and it couldn't move kept apps anyway).
- `managr check` of a built-in that writes a rail key notes the write as
  dropped: it checks every mod as yours.
- herdr's own mods (`herdr:`) share through herdr's `shared.json`, a
  store of its own, untouched here.
