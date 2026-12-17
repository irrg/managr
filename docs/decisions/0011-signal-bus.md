# 0011. Managr's own signal bus

2026-12-14. Accepted.

## Decision

Anything sends signals to `bus.sock` in Application Support (yours only), one JSON message per line: put, done, dismiss, list, watch. Signals are kept in `signals.json`; `managr signal` sends from a shell. This replaced the pipeline on herdr-core (`bin/`, `lib/`, `adapters/`).

## Why

Senders shouldn't need herdr-core running, and a socket is the simplest thing every tool can reach.

## Considered

- **herdr-core documents** (one per signal), the first design.

## Costs

- Managr owns the store and the format (`docs/signal-format.md`, plus `app` and `settle`).
