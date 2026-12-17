# 0005. Every mod owns its box

2026-12-12. Accepted.

## Decision

A mod owns its own look and contents, and nothing else. A mod that hosts others gives each a slot and never reaches inside it, like an iframe.

## Why

Mods stay independent, and any mod can host others: the rail is just a mod with slots.

## Considered

- **Hosts styling their children.** Simpler at first, tangled later.

## Costs

- Mods coordinate through Managr (`shared()`, `share()`), not with each other directly.
