# 0023. Location only for the Wi-Fi network's name, asked on first use

Status: stays in main as a general fact for mods (`wifiName()`, the `location` capability). The Menu Bar band that first called it is parked on branch menubar-manager, see 0027.

2026-12-20. Accepted.

## Decision

Managr asks macOS for Location ("when in use") only so it can read the
Wi-Fi network's name, which macOS 14 and later hide from apps without it.
It asks the first time a mod calls `wifiName()` (the Menu Bar band, while
it shows Wi-Fi), never at launch, and never reads where you are.

Mods declare it as the `location` capability. Preferences shows it as
sensitive, not high risk. `app/Managr.entitlements` gains
`com.apple.security.personal-information.location` (helpers share the
file), and Managr's and helpers' Info.plist the Location usage texts.
Preferences › Permissions lists Location once macOS has asked.

## Why

"Connected" says little; the network's name says which one. A Location
prompt at launch, for a name most people may not want shown, would be
the wrong first question.

## Costs

- A permission prompt that reads as "Managr wants your location", for a
  network name. The usage text says why.
- The first read after asking answers null; the name shows on the next
  refresh once allowed.
