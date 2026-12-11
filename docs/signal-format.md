# Signal format (v1)

A **signal** is one thing that wants attention, plus the actions that resolve it.
Signals live in herdr-core as documents (`doc.get` / `doc.set`), so any client
(a herdr mod, a script, the Sidestep app later) can read them and hear changes
through `events.subscribe`.

## Constraints from herdr-core

- Document names: 1–32 characters of `a-z 0-9 - _ .`, starting with a letter or
  digit (`check_name` in herdr-core's `addr.rs`). No slashes.
- Each value is at most 1 MiB of JSON.
- Writes carry the version they read; a stale write fails with `conflict`.
- There is no "list documents" call, so Sidestep keeps an index document.

## Names

| Document | Name | Holds |
| --- | --- | --- |
| Signal | `sig.<source>.<key>` | The signal, written by its adapter |
| State | `st.<source>.<key>` | Your snooze and dismiss, written by surfaces |
| Index | `sidestep.index` | Every live signal name and when it last changed |

- `<source>`: 1–12 characters of `a-z 0-9 -`, for example `herdr`, `devonthink`, `fastmail`.
- `<key>`: the first 10 hex characters of SHA-256 of `<source>:<id>`, where `<id>`
  is the source's own id (a terminal address, a DEVONthink UUID, a JMAP email id).
  The native id is kept inside the value, so the key never needs reversing.

Subscribe to `sig.*` and `st.*` to hear every change; read `sidestep.index` once at start.

## Signal value

```json
{
  "v": 1,
  "source": "devonthink",
  "id": "8F2C…",
  "kind": "scan",
  "title": "Scanned: Water bill, December",
  "detail": "Global Inbox · 2 pages",
  "urgency": "normal",
  "created": "2026-12-09T18:04:11Z",
  "updated": "2026-12-09T18:04:11Z",
  "actions": [
    { "type": "open-url", "label": "Reveal", "url": "x-devonthink-item://8F2C…" }
  ]
}
```

| Field | Required | Meaning |
| --- | --- | --- |
| `v` | yes | Format version, `1` |
| `source`, `id` | yes | Where it came from and the source's own id |
| `kind` | yes | Free text the surface may style by: `question`, `scan`, `mail`, `mention` |
| `title` | yes | One line |
| `detail` | no | One more line |
| `urgency` | no | `low`, `normal` (default) or `high` |
| `created`, `updated` | yes | ISO 8601, UTC |
| `actions` | no | What the surface offers, first one is the default |
| `thread` | no | A shared string that groups signals from one piece of work |

### Actions

| `type` | Fields | Does |
| --- | --- | --- |
| `open-url` | `url` | Opens the URL (the default browser in the MVP) |
| `focus-pane` | `terminal` | Focuses a herdr terminal, e.g. `t7` |
| `run` | `argv` | Runs a command, no shell |

Every action may carry a `label`.

## State value

```json
{ "v": 1, "snoozedUntil": "2026-12-10T09:00:00Z", "dismissed": false }
```

Missing state means shown. Adapters never write state.

## Lifecycle

- **New or changed:** the adapter writes `sig.…` and adds or bumps its name in `sidestep.index`.
- **Done:** the source says so (the agent moved on, the email was read). The
  adapter writes `null` to `sig.…` and `st.…`, and removes the name from the index.
- **Snooze / dismiss:** the surface writes `st.…` only.
- **Conflicts:** on `conflict`, read again and retry. Signals and state have one
  writer each, so only the index sees contention, and its updates are small.

`bin/sidestep-signal` does all of this; adapters should use it rather than
talking to core themselves.
