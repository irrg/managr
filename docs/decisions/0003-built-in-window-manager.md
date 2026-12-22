# 0003. The window manager is built in: an embedded Rift fork

2026-12-10. Accepted. Parked by 0029: the embedded Rift is on branch `spaces`; Managr only reads windows (0028).

## Decision

Rift runs inside Managr's process, from our fork (irrg/rift, branch `managr`). Spaces stay unmanaged until you turn them on (⌥Z or a mod asking).

## Why

One app to install and one set of permissions. The first plan drove AeroSpace over its socket; owning the engine lets Managr fix what it needs.

## Considered

- **Driving AeroSpace.** A second app to install and run, and no way to change its behaviour.
- **Writing our own.** Too big; Rift already does it in Rust.

## Costs

- We maintain a fork and keep it in step with upstream (never pushing there without asking).
- Rift's bugs are ours to fix (see 0018).
- Accessibility is granted to Managr, and read only at launch.
