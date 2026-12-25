# 0044. A mod is never trusted beyond its host

2026-12-25. Accepted. Linear MAN-37. Builds on 0021 and 0043.

## Decision

Trust follows the host as well as the name. A built-in mod drawn inside a
mod you add runs **capped**: not trusted, and without the capabilities
its own mod.json declares (`privileged::Caller::capped`). Its calls that
need a capability are refused, macOS's and Managr's own alike; it writes
no settings and no clipboard; it reads only public `shared()` keys.

- **Where a host is yours:** `Mod()` in a mod of yours (at any depth: the
  mod drawing now is looked up by its script view, `mods::view_trusted`);
  a surface a mod of yours opens with `openSurface()`; a tile of a
  `stack` of yours. Mods Managr opens itself (the rail, popovers, tiles,
  Preferences, setup) have a trusted host, and built-ins in them stay
  trusted: the rail draws as before.
- **Not drawn in a host of yours at all:** Preferences, `setup` and
  herdr's own mods. They act for you on a click; the host would pick
  their props and draw around them. Preferences' functions also need a
  trusted caller now, as setup's did.
- **Kept apart:** a host of yours keeps its embedded mods under keys of
  its own, and opens surfaces under keys of its own, so it can't reach a
  copy a trusted host embedded, push props into it, or replace Managr's
  popover or setup card.
- **A mod you add keeps its own capabilities** wherever it's drawn: two
  mods of yours are equally trusted.

## Why

`Mod()` checked only that the embedded mod was on, and trust came from
its name. A mod you add could embed a built-in (or Preferences), choose
its props and draw over it, and the built-in acted with Managr's grants
and its own declarations, which were written for Managr's code.

## Considered

- **Refusing every built-in inside a host of yours.** Safest, but takes
  away display-only mods (calendar's date, Trash) that are useful in
  your own hosts. Capped, they still draw.
- **Intersecting the host's and the mod's capabilities.** Closer to what a
  host could grant, but more rules to get wrong; capped is simpler and
  can grow into it.
- **Trust by window** (the rail's window is trusted). Wrong for a mod of
  yours drawn in the rail as a section.

## Costs

- A built-in in your host shows less (no events, windows or settings);
  its errors say why. Since MAN-39 that includes `activateApp()` and
  `raiseWindow()`: in your copy of the rail (Edit a Copy), the built-in
  `apps` section no longer opens or raises the app you click.
- If the mod drawing can't be told (a view Managr didn't load), the host
  counts as yours: a built-in there runs capped. The log says so
  ("drawn inside a mod of yours").
- Not covered: a mod of yours opening a surface over a trusted window
  (clickjacking); that's the gate's design.
