# 0010. Apache-2.0, with pinned dependencies

2026-12-13, 2026-12-14. Accepted.

## Decision

Managr is Apache-2.0; `NOTICE` credits Rift and herdr-app, whose code is built in. herdr-app is a git dependency pinned by `rev`, moved on purpose and everywhere at once. GPL projects are for ideas only.

## Why

Compatible with what's built in. A pinned engine means builds don't change under us.

## Considered

- **Following herdr-app's latest.** Breaks without warning.

## Costs

- Updating herdr-app is a deliberate step; `Cargo.lock` started from herdr-app's.
