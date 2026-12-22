# 0026. The Menu Bar mod gets a bar of its own, on the menu bar

Status: parked on branch menubar-manager, removed from main 2026-12-22, see 0027.

2026-12-20. Accepted. Changed the same day: the bar moved from under the
menu bar onto it. 2026-12-21: a capsule, clear of the privacy indicator's
corner, with More at its left end. Later that day: it ends just past the
clock instead of a fixed 24 pt short of the edge (the clock's last digit
peeked out), and it's a rounded rectangle.

## Decision

The Menu Bar mod's kept items show, by default, in a bar of their own on
the main screen's menu bar, over the items macOS draws there (`place`:
`"bar"`; `"rail"` keeps today's band). Managr opens the mod as a second
surface at launch (macOS 27, where there are menu bar items), with `bar`
in its props; the mod shows or hides itself by `place`.

- **Where:** centred in the menu bar's height (24 pt tall in a 33 pt menu
  bar), from the left edge of the leftmost item drawn there
  (`menuBarItems()`, not switched off, and `menuBarDrawn()`, which counts
  what isn't listed: Managr's own item, the System & App Protection
  Override indicator, items without a menu) to 2 pt past the right end of the
  rightmost one (the clock), never closer than 4 pt to the screen's
  edge, so it covers them, the clock and Control Center too, but not the
  corner right of the clock where macOS shows its privacy indicator (that
  dot's window isn't listed while nothing records; with no item known,
  the bar stops a fixed 24 pt short of the edge); at
  least as wide as its own icons, growing left. More sits at its left
  end, a divider after it, the kept items at its right end. Its window is
  the bar, so clicks beside it reach the menu bar. It never covers the front app's menus
  (`appMenus()`, through Accessibility): reaching them, it stops short and
  says so once in Managr's log (`log()`).
- **Over the menu bar:** its window is one level above the status level
  (`overMenuBar()`, 26), above the menu bar (24) and its items and
  Managr's other surfaces (25), under menus (101), so an item's own menu
  still opens over it. It joins every space, stays put in Mission Control
  and stays out of window cycling, as every surface does.
- **Look:** a rounded rectangle (7 pt corners), solid in the rail's colors (0013) with its edge, no
  shadow; 16 pt glyphs 10 pt apart, as macOS draws its items.
- **With the menu bar:** it hides while the menu bar does (a full-screen
  app's space, or a menu bar that hides itself), read from the window
  server's own menu bar window (`menuBar()`), and comes back with it. A
  macOS that lists no such window keeps the bar shown.
- **Clicks:** the whole bar takes clicks (what's under it is covered).
  Pressing an item under it lets clicks through while it runs: the mod
  holds `ignoreMouse(true)` until its `pressItem()` is done and half a
  second after, and Managr says when it synthesizes a click
  (`pointer().synthetic`, set 80 ms before the click is sent) so a press
  from a card or a peek at a hidden Apple item gets through too.
- Cards and hover tags open below it, with the way down to a card kept
  open. With `place` `"bar"` the rail leaves `menubar` out of its items,
  without changing your list.

The bar doesn't depend on the rail (0001): it shows while the rail is
hidden. Rift isn't told about it: it's on the menu bar, outside the usable
area. Hiding menu bar items (0020) applies while the bar shows, as it did
while the band was in the rail.

## Why

A menu bar item's own menu opens under the item, in the menu bar. Beside a
rail on a side or the bottom, that's across the screen from the icon you
clicked; on the menu bar, it opens right under it. Under the menu bar (the
first version), the bar sat in front of windows and doubled the icons
above it; on it, the bar takes the place of what it shows.

## Considered

- **The band in the rail only** (until now). Native menus open far from it,
  and a band of icons crowds a narrow rail.
- **Under the menu bar**, a few icons wide (the first version). It covered
  the top of windows and left the real items showing above it.
- **The rail opening the bar.** It would tie a second surface to the rail's
  mod; Managr opening it keeps the core usable without the rail.
- **Rewriting the rail's `items`** to drop `menubar`. Changing your settings
  behind your back; skipping it while `place` is `"bar"` is undone by
  switching back.
- **Letting clicks through the bar's empty part.** They'd press items you
  can't see.

## Costs

- A second always-on surface window, and a second copy of the mod polling
  while it shows (only one of the two reads at a time: each idles when
  `place` isn't its own); the bar also reads the window list four times a
  second and the front app's menus once a second.
- With the default `place`, the bar appears for everyone on macOS 27 with
  the Menu Bar mod on, in the rail or not, and so does hiding menu bar
  items (`hide_in_menu_bar`, "all" by default) once the menu bar's settings
  file is allowed.
- Items you don't keep are under the bar: reach them through More.
- A synthesized click waits 80 ms so the bar can let it through. Your copy
  of the mod runs its presses in its helper, where Managr can't say it's
  clicking: there the mod's own hold covers presses from the bar only.
- Menu bar managers (Thaw, Ice) draw at the menu bar's level and end up
  under the bar too.
