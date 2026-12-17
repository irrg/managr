# 0022. Hardened runtime, checked callers, high-risk capabilities

2026-12-17. Accepted.

## Decision

Managr, its tile helpers and mods' helpers are signed with the hardened
runtime (library validation included) and `app/Managr.entitlements`:
Apple Events and calendars, nothing else. Managr's socket and each mod's
helper socket answer only callers signed with Managr's certificate and the
hardened runtime: Managr's socket its own tiles, a helper Managr itself
(identifier `dev.irrg.managr`, an app outside Application Support) or its
mod's tile. A helper re-checks each request against its mod's mod.json.

Scripts that hand an app code to run (`do script`, `do JavaScript`,
`execute`, `run shortcut`, `create window … command`) need the `runCode`
capability. Preferences shows `runCode`, `automation:*` and automation of
Terminal, iTerm2, System Events, Script Editor, Shortcuts and browsers in
the alert color.

Old helpers of built-in mods are never started again. Preferences lists
them under "No longer used", with a button that moves one to the Trash;
nothing deletes them on its own, since System Settings' entries point at
them.

## Why

Any process of yours could ask a mod's helper to use its permissions, and
a declared Terminal or browser is code execution in all but name.

## Costs

- Ad hoc builds can't use the sockets at all.
- iTerm's `write text` can't be used even with `runCode` (`write` is
  refused for files).
