# Decisions

Why Managr is built the way it is: one short record per decision, in the
order they were made. A record isn't rewritten when things change; a later
one that replaces it says so, and the earlier one gets a line pointing to it.

Each record says what was decided, why, what else was considered, and what
it costs. The design doc (Claude Docs, linked from CLAUDE.md) says what
Managr is; these say why the code looks like it does.

| # | Decision | Date |
| --- | --- | --- |
| 0001 | [Managr is signal management; the rail is one surface](0001-signal-management.md) | 2026-12-09 |
| 0002 | [Rust, on herdr's mod engine](0002-rust-on-herdrs-mod-engine.md) | 2026-12-09 |
| 0003 | [The window manager is built in: an embedded Rift fork](0003-built-in-window-manager.md) | 2026-12-10 |
| 0004 | [One kind of thing, shown in different places](0004-mods-in-places-with-routes.md) | 2026-12-10 |
| 0005 | [Every mod owns its box](0005-mods-own-their-box.md) | 2026-12-12 |
| 0006 | [One settings.json, a block per mod, comments kept](0006-settings-json.md) | 2026-12-12 |
| 0007 | [A versioned mod spec](0007-versioned-mod-spec.md) | 2026-12-12 |
| 0008 | [Browser tabs through Apple Events](0008-tabs-through-apple-events.md) | 2026-12-13 |
| 0009 | [macOS 26 and 27 only](0009-macos-26-and-27.md) | 2026-12-13 |
| 0010 | [Apache-2.0, with pinned dependencies](0010-license-and-dependencies.md) | 2026-12-13 |
| 0011 | [Managr's own signal bus](0011-signal-bus.md) | 2026-12-14 |
| 0012 | [Everything visible is a mod; Rust gives facts and verbs](0012-everything-visible-is-a-mod.md) | 2026-12-15 |
| 0013 | [Mod surfaces are solid](0013-solid-surfaces.md) | 2026-12-15 |
| 0014 | [Mods stay JavaScript](0014-mods-stay-javascript.md) | 2026-12-16 |
| 0015 | [Managr is an agent app; tiles are helper apps](0015-agent-app-and-tile-helpers.md) | 2026-12-16 |
| 0016 | [Per-mod permissions, through a helper app per mod](0016-per-mod-permissions.md) | 2026-12-16 |
| 0017 | [Preferences is a mod, always the built-in copy](0017-preferences-is-a-mod.md) | 2026-12-16 |
| 0018 | [Rift floats; windows keep their frames, on screen](0018-rift-floating.md) | 2026-12-15 |
| 0019 | [Hiding the Dock is opt-in and restores](0019-hiding-the-dock.md) | 2026-12-16 |
| 0020 | [Hiding menu bar items is opt-in and restores](0020-hiding-menu-bar-items.md) | 2026-12-17 |
| 0021 | [Built-in mods use Managr's permissions; mods declare capabilities](0021-built-in-mods-use-managrs-permissions.md) | 2026-12-17 |
| 0022 | [Hardened runtime, checked callers, high-risk capabilities](0022-hardened-runtime-and-high-risk-capabilities.md) | 2026-12-17 |
| 0023 | [Location only for the Wi-Fi network's name, asked on first use](0023-location-for-the-wifi-name.md) | 2026-12-20 |
| 0024 | [Describer mods: plain JS, in a bare context of their own](0024-describer-mods.md) | 2026-12-20 |
| 0025 | [Menu bar items take mods through routes; network facts without a permission](0025-menu-bar-item-routes.md) | 2026-12-20 |
| 0026 | [The Menu Bar mod gets a bar of its own](0026-the-menu-bar-bar.md) | 2026-12-20 |
| 0027 | [The menu bar manager leaves main, parked on a branch](0027-menu-bar-manager-parked.md) | 2026-12-22 |
| 0028 | [Rift is optional: spaces come from a mod that talks to real Rift](0028-rift-is-optional.md) | 2026-12-22 |
| 0029 | [0.1 ships without spaces; spaces and embedded Rift parked on branch spaces](0029-no-spaces-in-0.1.md) | 2026-12-22 |
| 0030 | [The rail is a list of sections, each a mod](0030-rail-sections.md) | 2026-12-22 |
| 0031 | [Wide mode leaves main, parked on branch wide-mode](0031-wide-mode-parked.md) | 2026-12-22 |
| 0032 | [Built-in mods load from the signed app, which nothing writes to](0032-built-ins-stay-in-the-signed-app.md) | 2026-12-22 |
| 0033 | [Public IP: one request on a click, to Cloudflare](0033-public-ip-from-cloudflare.md) | 2026-12-23 |
| 0034 | [Everything of yours is in ~/.config/managr](0034-everything-of-yours-in-config.md) | 2026-12-23 |
| 0035 | [Launchable mods are apps in ~/Applications/Managr](0035-launchable-mods-are-apps.md) | 2026-12-23 |
| 0036 | [Themes: three tiers of tokens, Managr's look as the default preset](0036-themes.md) | 2026-12-23 |
| 0037 | [Managr's theme is the design's; themes can ship built in](0037-the-designs-default-theme.md) | 2026-12-23 |
| 0038 | [Built-in mods read only tokens, and a lint keeps it so](0038-built-ins-read-only-tokens.md) | 2026-12-23 |
| 0039 | [Scoped tokens: a theme overrides tokens for one mod by name](0039-scoped-tokens.md) | 2026-12-23 |
| 0040 | [First-run setup: three steps beside the rail, recorded once](0040-first-run-setup.md) | 2026-12-23 |
| 0041 | [Preferences in pages: settings as controls, themes, and Reset…](0041-preferences-pages.md) | 2026-12-23 |
| 0042 | [A check draws a host's embedded mods](0042-check-draws-embedded-mods.md) | 2026-12-24 |
| 0043 | [Managr's own facts and verbs need capabilities from mods you add](0043-managrs-own-facts-need-capabilities.md) | 2026-12-25 |
| 0044 | [A mod is never trusted beyond its host](0044-embedded-mods-trusted-no-more-than-their-host.md) | 2026-12-25 |
| 0045 | [Each mod's shared data lives under its own name](0045-shared-keys-under-each-mods-name.md) | 2026-12-25 |
| 0046 | [Your mods' windows can't cover Managr's approval windows](0046-approval-windows-above-mods.md) | 2026-12-25 |
| 0047 | [`managr shot` is off until you turn it on](0047-shots-are-opt-in.md) | 2026-12-26 |
