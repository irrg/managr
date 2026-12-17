# 0012. Everything visible is a mod; Rust gives facts and verbs

2026-12-15. Accepted.

## Decision

Rust tells mods what's true (facts, with change events) and does what they ask (verbs). It never decides how anything looks or behaves. The Rust Rail was rebuilt as mods (`rail`, `apps`, `spaces`, `popover`, …) and retired.

## Why

Changing a surface becomes saving a file, and no surface grows too big to fail, as the Rust Rail had.

## Considered

- **Keeping the Rust Rail** and adding mods beside it.

## Costs

- The `managr` module keeps growing (each new need is a fact or a verb).
- Everything runs through QuickJS; it has kept up so far.
