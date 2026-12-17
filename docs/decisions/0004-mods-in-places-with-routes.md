# 0004. One kind of thing, shown in different places

2026-12-10, 2026-12-11. Accepted.

## Decision

The rail, popovers, tiles and cards are one system: mods, placed in places. An ordered list of **routes** (first match wins, `*` last) picks which mod fills an app's spot in the rail or its popover.

## Why

A full-height column covered work too often. One model beats a widget type per surface.

## Considered

- **A separate widget type per surface.**

## Costs

- A mod has to handle several places and sizes (`props().place`).
