# 0020. Hiding the menu bar is opt-in and restores

2026-12-17. Accepted.

## Decision

With `hide_menu_bar` on (menubar mod) and the menu bar band in the rail, Managr sets "Automatically hide and show the menu bar" to Always: the global `_HIHideMenuBar`, announced to running apps with the `AppleInterfaceMenuBarHidingChangedNotification` distributed notification. Your value (or its absence) is saved first and put back when the setting is off, the band leaves the rail, the rail is off, or Managr quits; after a crash, the next launch. Off by default, like `hide_dock` (0019).

## Why

The band shows what the menu bar's right side does, so the bar itself is just in the way. App menus still come down at the top edge. Changing someone's system setting has to be their choice, and undoable.

## Considered

- **Exam mode (`NSApplicationPresentationHideMenuBar`, kiosk options).** Only works while Managr is the front app, and it's meant for locking a Mac down, not for daily use.
- **Hiding single items.** The band already chooses what it shows; hiding others' menu extras means private API or Accessibility tricks. Later, maybe.

## Costs

- Not a documented API: the key and notification are what System Settings uses, and could change in a release.
- The bar still slides down when the pointer reaches the top.
