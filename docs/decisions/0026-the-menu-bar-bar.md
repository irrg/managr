# 0026. The Menu Bar mod gets a bar of its own

2026-12-20. Accepted.

## Decision

The Menu Bar mod's kept items show, by default, in a small bar of their
own at the main screen's top right, just under the menu bar (`place`:
`"bar"`; `"rail"` keeps today's band). Managr opens the mod as a second
surface at launch (macOS 27, where there are menu bar items), with `bar`
in its props; the mod shows or hides itself by `place`, places itself as
tall as the menu bar and as wide as its icons, growing left, and lets
clicks through around itself, as the rail does. Cards and hover tags open
below it, with the way down to a card kept open (the popover's bridge now
runs down too). With `place` `"bar"` the rail leaves `menubar` out of its
items, without changing your list.

The bar doesn't depend on the rail (0001): it shows while the rail is
hidden, and it reaches the rail only through `shared("rail:frame")`, the
rail's frame while it shows for good, so a right-side rail pushes the bar
left of it. Rift isn't told to keep clear of the bar: windows float (0018)
and the bar is a few icons wide. Hiding menu bar items (0020) applies
while the bar shows, as it did while the band was in the rail.

## Why

A menu bar item's own menu opens under the item, in the menu bar. Beside a
rail on a side or the bottom, that's across the screen from the icon you
clicked; under the menu bar, it opens right beside it. And the rail stays
what it's best at: apps and spaces.

## Considered

- **The band in the rail only** (until now). Native menus open far from it,
  and a band of icons crowds a narrow rail.
- **The rail opening the bar.** It would tie a second surface to the rail's
  mod; Managr opening it keeps the core usable without the rail.
- **Rewriting the rail's `items`** to drop `menubar`. Changing your settings
  behind your back; skipping it while `place` is `"bar"` is undone by
  switching back.

## Costs

- A second always-on surface window, and a second copy of the mod polling
  while it shows (only one of the two reads at a time: each idles when
  `place` isn't its own).
- With the default `place`, the bar appears for everyone on macOS 27 with
  the Menu Bar mod on, in the rail or not, and so does hiding menu bar
  items (`hide_in_menu_bar`, "all" by default) once the menu bar's settings
  file is allowed: before, it needed the band in the rail too.
- The bar takes the rail's `surface` look; it has no `surface` of its own,
  since one would box the Menu Bar mod's card in popovers too.
