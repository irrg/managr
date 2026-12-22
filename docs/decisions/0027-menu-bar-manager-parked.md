# 0027. The menu bar manager leaves main, parked on a branch

2026-12-22. Accepted. Parks 0020, 0024, 0026 and 0025's routes.

## Decision

The menu bar manager comes out of main: reading, pressing and hiding other
apps' menu bar items (`menubar_items.rs`, `menubar_hide.rs`,
`menubar_access.rs`), the Menu Bar mod with its band and its bar,
describer mods and OneDrive status, menu bar item routes, the built-in
Wi-Fi mod, `battery()`, the `menuBar` and `menuBarHiding` capabilities
and the menu bar file's Allow…. It lives on branch `menubar-manager`, as
the future demo for a Thaw integration. Managr's own menu bar item, Dock
hiding, the wide rail and `small_icons` stay, and so do the Wi-Fi and
network facts (`wifiInfo()`, `networkRates()`, `wifiName()`, the
`network` and `location` capabilities, the Location entitlement and
usage texts), for a Wi-Fi panel mod of their own later.

## Why

It was scope creep for 0.1: a menu bar manager is a product of its own.
The branch keeps it as the start of a Thaw integration's demo. Out of
main, Managr no longer writes System Settings' menu bar switches or asks
for the switches file.

## Considered

- **Keep it, switched off.** Dead code that still writes system settings
  and keeps the spec and tests big.

## Costs

- The work waits on the branch and drifts from main; bringing it back
  means a merge.
- state.json may still hold `menubar_saved` from before. Nothing reads it,
  and it stays in the file. If an older Managr was killed while hiding
  items, nothing on main restores them: run the branch once and quit it,
  or switch them back on in System Settings › Menu Bar.
