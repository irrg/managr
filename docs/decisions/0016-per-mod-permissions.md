# 0016. Per-mod permissions, through a helper app per mod

2026-12-16. Accepted. Since 0021, only for mods you add: built-in mods use Managr's permissions.

## Decision

What macOS asks permission for (AppleScript, browser tabs, calendar events,
window pictures) runs in a background helper app of the calling mod's own,
not in Managr. The mod still draws in Managr or its tile; only the call
crosses over, as a line of JSON over the helper's socket (`broker.rs`).

Each helper is `brokers/Managr <Title>.app` in Application Support, with
the bundle id `dev.irrg.managr.mod.<mod>`. It holds a clone of Managr's
program, signed with Managr's own certificate, and is started with `open`.
It has no window, no Dock icon and nothing in ⌘-Tab, and quits when the
process that started it does.

## Why

With everything running in Managr, one permission covered every mod: allow
Managr to control Finder and any mod could. Per mod, you can allow Music to
control Music and say no to a mod you don't trust, and System Settings
lists each by name.

## Considered

- **Running mods in their own process to draw.** macOS has no supported
  way for one app to draw inside another's window, so the rail's mods
  have to draw in Managr.
- **Renaming the running process** (LaunchServices' display name). The
  name changed in macOS's app list but not where permissions and ⌘-Tab
  read it: they read the bundle's.
- **Linking to Managr's program** instead of cloning it. A symbolic link
  makes the process Managr's again; a hard link keeps Managr's signature.
- **Ad hoc signatures.** They change with every build, and macOS ties what
  you've allowed to the signature, so every rebuild asked again.

## Costs

- One small process per mod that has asked for anything, started on its
  first call.
- A round trip per call (milliseconds).
- Names have to start with Managr ("Managr Music"): a bare "Music" in a
  permission prompt reads as Apple's app, or something posing as it. The
  bundle's folder has the same name, since macOS shows the folder's.
- A helper has to connect to the window server itself (NSApplication, never
  run), or ScreenCaptureKit aborts.
- Screen Recording applies only from an app's start, so the window
  preview's helper quits after a refusal to pick up a new grant.
- Permissions given to Managr before this don't carry over to the helpers.
