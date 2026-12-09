# marmot

Signal management on top of [herdr](https://herdr.dev): the things that want your
attention (agent questions, new scans, mail, mentions) in one scriptable place,
each with the action that resolves it. Working name.

Design doc: https://claude.ai/artifact/PisaRc2wsP1tpsZ6TPVEEi

## Status

MVP step 1 of 7: the signal format.

- [docs/signal-format.md](docs/signal-format.md): how signals are named and stored in herdr-core
- [schema/signal.schema.json](schema/signal.schema.json): the signal value as JSON Schema
- [bin/marmot-signal](bin/marmot-signal): write, read, snooze and settle signals

## Try it

Needs Node 18+ and a running herdr-core (`hc`).

```sh
echo '{"source":"test","id":"hello","kind":"question","title":"Hello from marmot"}' | bin/marmot-signal put
bin/marmot-signal ls
bin/marmot-signal state test hello --snooze 2026-12-10T09:00:00Z
bin/marmot-signal done test hello
```

Watch changes live with `hc events --doc 'sig.*' --doc 'st.*'`.
