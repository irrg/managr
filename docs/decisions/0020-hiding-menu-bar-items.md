# 0020. Hiding menu bar items is opt-in and restores

Status: parked on branch menubar-manager, removed from main 2026-12-22, see 0027.

2026-12-17. Accepted. Since 0026, hiding also applies while the Menu Bar mod's bar shows.

## Decision

While the Menu Bar band is in the rail's items, Managr hides menu bar items
from macOS's menu bar (`hide_in_menu_bar`: off, kept or all; all by
default), so they live in the rail. It flips macOS's own switches: System
Settings › Menu Bar › Allow in the Menu Bar for apps (Control Center's
`trackedApplications` list) and the Menu Bar Controls checkboxes for
Apple's items (`com.apple.controlcenter`, 8 hides). Managr does the writes
(0021). The list's file is protected: you choose it once in an Open panel
from Preferences › Permissions (Chest's way), and Managr keeps a
security-scoped bookmark (`menubar-allow-list.bookmark`) and opens it
again at each launch. Until then nothing changes and the band says how.

Each switch's old value is saved in state.json first and put back when
the setting is off, the band leaves the rail or the rail hides, or Managr
quits; after a crash, the next launch. Switches you had off stay off.

## Why

The band shows the menu bar's items; showing them twice wastes the menu
bar. Like the Dock (0019), changing System Settings has to be your choice
and undoable, so it waits for the band and the permission.

## Considered

- **Exam mode's allow list** (MenuBarAgent's assessment assertion). No
  permission, but it hides Focus and the camera and microphone indicator,
  and every app outside /Applications.
- **Full Disk Access** for the Menu Bar mod's helper (the first version).
  Far more access than one file needs.

## Costs

- An app hidden this way still has its item in Accessibility (under the
  app's extras menu bar), so the band reads and presses it. Apple's items
  vanish: the band shows them as last seen, and a click shows one for a
  moment, clicks it, and hides it again when its menu closes.
- The clock, Control Center, Battery, Spotlight, Text Input and Weather
  aren't hidden (no switch, or one not mapped yet).
- Something you switch back on in System Settings is hidden again within
  30 seconds while the setting is on.
