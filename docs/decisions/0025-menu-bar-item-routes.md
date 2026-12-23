# 0025. Menu bar items take mods through routes; network facts without a permission

Status: menu bar item routes parked on branch menubar-manager, removed from main 2026-12-22, see 0027. The network facts (`wifiInfo()`, `networkRates()`, the `network` capability) stay in main as general facts. The public IP left out here came later, on a click (0033).

2026-12-20. Accepted.

## Decision

The Menu Bar mod's `routes` setting (`{ match, icon?, card? }`, first match
naming that kind wins, defaults in its mod.json) gives a menu bar item a
mod: `icon` draws it in the band (the narrow cell and the wide row's icon),
`card` takes its card, with "Open <name> menu…" under it falling back to
the item's own menu or a press. Describers still name the item. Routes
are resolved in Rust (`route(names, "menuBarIcon" | "menuBarCard")`), so
switched-off mods fall through as they do for apps.

Two host facts back the built-in `wifi` mod, routed to
`com.apple.menuextra.wifi` by default: `wifiInfo()` (CoreWLAN, getifaddrs
and the routing table) and `networkRates()` (interface byte counters,
diffed in Rust). macOS guards neither, so they run in Managr for any mod,
behind a new `network` capability with a why. The network's name in
`wifiInfo()` only goes to built-in mods that declare `location` too, and
only once Location is allowed: it never asks (0023 stands). There is no
public IP address, which would mean asking a server outside the Mac.

## Why

The same routes that put Music in the rail can put a better Wi-Fi in the
band, without the Menu Bar mod learning about each item. Signal, channel
and live traffic say more than three bars.

## Considered

- **Routes resolved in the Menu Bar mod's JS**: no way to skip
  switched-off mods, and a second glob to keep in step.
- **Network facts through mods' helpers**: a helper process per mod for
  facts that need no permission.
- **Public IP**: needs an outside service; left out.

## Costs

- Your mods' `wifiInfo()` has no network name (Managr's Location isn't
  theirs); they call `wifiName()`, through their helper.
- Rates are one shared reading: two mods polling get rates over each
  other's intervals (calls under 0.5 s apart reuse the last).
- A routed mod sees its item's title without the `menuBar` capability;
  routes are the user's to set.
- Embedded mods now unload when their window closes (they used to stay,
  timers and all); a routed mod still polls only while drawn, for a band
  item moved to More, say.
