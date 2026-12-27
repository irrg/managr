# 0047. `managr shot` is off until you turn it on

2026-12-26. Accepted. Linear MAN-16. Builds on the agent loop (plan step 3)
and 0046.

## Decision

`managr shot` asks the running Managr for a picture of what it draws.
Managr answers only its own signed program (`broker::caller_is_managr`), and
now only while `managr.allowShots` in settings.json is `true`. It's off on a
fresh install.

- **Turning it on.** Preferences › Write Mods with AI has a switch, "Let
  agents take pictures", guarded (0046), with one line on what it lets
  agents see. Installing the Agent Skill or the `managr` command there
  for the first time (neither installed before) turns it on too, since
  that's the opt-in to the AI loop, and the page says so. Updating either
  leaves the switch as you set it. Preferences writes it through `setShotsAllowed()`, which only
  Preferences has; `setSetting()` refuses `managr.allowShots` from every
  mod, `managrSettings` or not.
- **Off.** Managr refuses the shot, and `managr shot` prints where to turn
  it on. The skill tells agents to ask the person, not to edit
  settings.json.
- **Logged.** Each shot served is logged, with the windows in it, the
  command's pid and the app it ran in (`bus::calling_app_of`); each
  refusal too, with the same. What a caller controls is quoted, so it
  can't forge a log line (`shot::serve_command`).
- **Checks.** `managr check --shot` draws a mod in the check's own process
  from samples and never asks Managr: not affected.
- **Existing installs.** Once, at launch (`shot::migrate`, recorded as
  `shots_setting` in state.json): when the setting isn't set and the skill
  or the command is already installed by Managr, it's set to `true`, and
  the log says so. Otherwise it stays off. Those installs already opted in
  to the loop, and turning shots off under them would break the loop
  silently for an agent mid-task.

## Why

Any process running as you can run Managr's program, so "only Managr's own
program" let anything get a picture of what Managr shows: calendar events,
tab titles, the Wi-Fi network's name. Those are behind privacy permissions
Managr holds and that process doesn't.

## Considered

- **Keychain or a TCC-like prompt per caller.** A real boundary against
  code running as you, but a prompt per shot breaks the agent loop, and a
  remembered grant is just this setting in a harder place. Left for later.
- **Asking on screen for each shot.** The same, and an agent can't click.
- **No migration.** Simpler, but the people who installed the skill would
  find `managr shot` refused with no change on their side.

## Costs

- It's a setting, not a sandbox: anything that can write your files can
  write settings.json and turn it on. It stops processes that only run
  programs, makes turning it on a choice you see in Preferences, and leaves
  a trace in the log. A Keychain-held grant would close the rest.
- Once on, anything running as you can take a picture, as before.
- An agent that hits "shots are off" has to ask you.
