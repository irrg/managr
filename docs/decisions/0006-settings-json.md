# 0006. One settings.json, a block per mod, comments kept

2026-12-12, 2026-12-13. Accepted.

## Decision

Everything you set lives in `~/.config/managr/settings.json`, one block per mod, applied within a second. Edits go through jsonc-parser's syntax tree, so your comments survive. `state.json` holds only what Managr tracks itself.

## Why

One place to look, easy to edit by hand or by an agent. Settings were spread over TOML files and Preferences pages before.

## Considered

- **A file per mod.**
- **Preferences pages per feature** (Spaces, Places): removed for each mod's JSON.

## Costs

- Two processes can write it (Preferences and the rail); each write rereads first.
- A broken file means defaults until it's fixed; Managr won't write to it meanwhile.
