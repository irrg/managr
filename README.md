# Sidestep

Signal management on top of [herdr](https://herdr.dev): the things that want your
attention (agent questions, new scans, mail, mentions) in one scriptable place,
each with the action that resolves it. Working name.

Design doc: https://claude.ai/artifact/PisaRc2wsP1tpsZ6TPVEEi

## Status

MVP steps 1–5 of 7: the signal format, herdr agents, the inbox panel in herdr, Sidestep v0 in Rust, and DEVONthink.

- [docs/signal-format.md](docs/signal-format.md): how signals are named and stored in herdr-core
- [schema/signal.schema.json](schema/signal.schema.json): the signal value as JSON Schema
- [bin/sidestep-signal](bin/sidestep-signal): write, read, snooze and settle signals
- [lib/signals.js](lib/signals.js): the library both use
- [adapters/herdr-agents.js](adapters/herdr-agents.js): herdr agents as signals
- [herdr-mod/sidestep-inbox](herdr-mod/sidestep-inbox): the inbox panel for herdr-app (fallback)
- [app](app): Sidestep v0, a floating native inbox window in Rust and GPUI

## Sidestep v0

```sh
cd app && cargo run --release
```

A floating window listing the same signals, live: it connects to herdr-core
through `hc connect` and follows `sig.*` and `st.*` changes. Click a signal
for its first action (an agent's pane is focused through `herdr-app do
pane.focus`), or use its buttons, Snooze 1h and Dismiss. Set `SIDESTEP_HC` if
`hc` is not on PATH.

## Set up

1. Link the inbox mod into herdr-app. The first time herdr-app sees it, it docks
   the panel on the right of the shown layout:

   ```sh
   ln -s ~/src/sidestep/herdr-mod/sidestep-inbox ~/.config/herdr-app/mods/sidestep-inbox
   ```

   If herdr-app doesn't pick up the link, copy the folder instead
   (`cp -R`), and copy again after changes.

2. Run the agents adapter in a herdr terminal, so it outlives the window:

   ```sh
   hc run --bg --name sidestep-agents node ~/src/sidestep/adapters/herdr-agents.js
   ```

The panel lists live signals, most urgent first. Click a signal for its first
action, or use its buttons: its actions, Snooze 1h, Dismiss. It updates as
signals change (it long-polls `sidestep-signal wait`). It expects the repo at
`~/src/sidestep` and `node` on your login shell's PATH.

## Sources

### herdr agents

Follows herdr-core's events. An agent that reports itself blocked (a question,
a permission, a sign-in), in error, or done becomes a signal with an Open action
that focuses its pane. It settles when the agent goes back to work, exits or is
removed. Only agents that report status through OSC 7501 show up; core never
guesses from screen text.

```sh
node adapters/herdr-agents.js          # follow until stopped
node adapters/herdr-agents.js --once   # catch up from a snapshot and exit
```

| Agent state | Signal | Urgency |
| --- | --- | --- |
| `blocked` | kind = the agent's `kind` (`question`, `permission`, `auth`) or `blocked` | high |
| `error` | `error` | high |
| `done` | `finished` | normal |
| anything else, exited, removed | settled | |

### DEVONthink

Each document at the top of the Global Inbox (a scan from DEVONthink To Go, a
clipped page) is a signal with an Open action, until it is filed or deleted.
Groups in the inbox are ignored. Nothing runs if DEVONthink is closed.

1. Install the smart rule script (already done on this Mac):

   ```sh
   osacompile -o ~/Library/Application\ Scripts/com.devon-technologies.think/Smart\ Rules/sidestep\ sync.scpt devonthink/sidestep-sync.applescript
   ```

2. In DEVONthink, Tools → New Smart Rule:
   - Search in: Global Inbox
   - Conditions: Kind is Any Document
   - Perform the following actions: On Import, and also On Moving Into
   - Action: Execute Script → External → `Sidestep sync`

3. Catch items filed away later with a periodic sync:

   ```sh
   hc run --bg --name sidestep-devonthink node ~/src/sidestep/adapters/devonthink.js --every 300
   ```

`node adapters/devonthink.js` syncs once by hand.

## Try it

Needs Node 18+ and a running herdr-core (`hc`).

```sh
echo '{"source":"test","id":"hello","kind":"question","title":"Hello from Sidestep"}' | bin/sidestep-signal put
bin/sidestep-signal ls
bin/sidestep-signal state test hello --snooze 2026-12-10T09:00:00Z
bin/sidestep-signal done test hello
```

Watch changes live with `hc events --doc 'sig.*' --doc 'st.*'`.
