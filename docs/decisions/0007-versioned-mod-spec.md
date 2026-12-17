# 0007. A versioned mod spec

2026-12-12. Accepted.

## Decision

`mods/README.md` is the mod spec, written to be handed to a person or a model as the whole brief. 0.x may break; from 1.0, every 1.x only adds. Managr notes mods written for a newer spec.

## Why

Mods will be written by others and by models; they need one stable brief.

## Considered

- **The code as the spec.**

## Costs

- The README has to move with the `managr` module and `props()`.
