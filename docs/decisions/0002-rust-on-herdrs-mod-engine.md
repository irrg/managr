# 0002. Rust, on herdr's mod engine

2026-12-09. Accepted.

## Decision

Managr is a Rust app built on herdr-app's `herdr-shell`: QuickJS runs mods' scripts, GPUI draws them.

## Why

Mods then work like herdr's, and Claude writes them the same way. The engine already existed.

## Considered

- **Swift.** Better Mac integration, but no mod engine; we'd build one.

## Costs

- Mac integration (menu bar, panels, permissions) goes through Objective-C bindings.
- We depend on herdr-app's patched GPUI and QuickJS (see 0010).
