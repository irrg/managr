# 0038. Built-in mods read only tokens, and a lint keeps it so

2026-12-23. Accepted. Linear MAN-26.

## Decision

No built-in mod writes a colour, size, radius or font of its own: each
reads `theme()` (0036, 0037) or uses `managr/ui`. `managr check` warns
about literal styles in any mod (`app/src/mods/literals.rs`: a number in a
style method, a sized preset, a named font, a hex colour), and a test fails
when a built-in has one. A literal that's meant carries a `// literal:`
comment saying why; the few left are proportions of the rail's icon size
(a setting, not a token) and the design's one shadow.

Two layout changes came with it. Every tile that isn't a stack starts with
the `titlebar` mod, the design's bar (components.md §4), in place of the
strip Rust drew; with it switched off, the strip comes back. And a popover
is `card()`'s box: an app's card has the app as its title, an item's mod
draws its own (the thing itself), and mods in it get the card's inner
width (252 with Managr's theme, was 276).

## Why

Under the `loud` theme anything still drawn by hand shows at once; a lint
is cheaper than finding them by eye after every change. The title bar and
the card had to be the same mod everywhere for the design's look to hold.

## Considered

A Node-side lint: the check is where mod authors already look, and it
covers mods of yours too. Parsing JavaScript properly: more than the shapes
these literals take need; the scanner reads text and misses literals in
template strings and constants outside style calls.

## Costs

The popover's mods get 24 points less than before. Numbers kept outside
style calls (an icon's shape ratios, chart geometry from §8) aren't
checked. The title bar mod is now part of every tile.
