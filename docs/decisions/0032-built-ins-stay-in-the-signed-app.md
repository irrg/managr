# 0032. Built-in mods load from the signed app, which nothing writes to

2026-12-22. Accepted. Builds on 0016, 0021 and 0022.

## Decision

Built-in mods keep loading from `Managr.app/Contents/Resources/mods`, and
nothing writes there at run time. herdr's runtime writes `gpui-kit.d.ts`
and `jsconfig.json` beside every mod it loads, but leaves a
`gpui-kit.d.ts` that already says the same and any `jsconfig.json` there
is. So `bundle.sh` writes both into each built-in before signing, with
the release program itself (`managr --bundle-types`, the runtime's own
function, under the policy each mod loads with: Preferences' types have
more in them), then checks that doing it again writes nothing and that
the seal holds. `managr check` on a mod inside an app checks a copy.
Tiles and helpers, which have no mods of their own, use the built-ins of
the Managr.app their Info.plist names, not a path compiled in.

## Why

Built-ins are trusted (they use Managr's own permissions) because they
come from the signed bundle. A write into it breaks the seal: `codesign
--verify` fails, notarization can't pass, and mods' helpers refuse calls
from a Managr whose signature isn't valid. herdr-shell has no switch to
skip the write or send it elsewhere, and patching it would move the
pinned `rev`.

## Considered

- **A copy outside the bundle** (Application Support, synced on start).
  Any process of the user's could change trusted code there, so every
  load would need checking against the bundle (hashes), or the copy kept
  read-only, which the user can undo. More code, and a second place
  trusted code comes from.
- **Read-only files and folders in the bundle.** The runtime only logs a
  failed write, but replacing the app (bundle.sh, Finder) would have to
  undo the permissions first.
- **A change to herdr-shell** (an option not to write editor files). The
  cleanest, but it moves the `rev`; worth proposing upstream.

## Costs

The pre-written files must match the runtime byte for byte: a change to
the components, the `managr` module's declarations or herdr's generator
is caught by bundle.sh's second pass and a Rust test, not by the type
system.
