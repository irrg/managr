# 0030. The rail is a list of sections, each a mod

2026-12-22. Accepted. Builds on 0004, 0005 and 0029.

## Decision

The rail's `sections` setting lists what it holds, in order, lines
between. Each section is a mod embedded with `Mod()` and props, in one of
three forms: `{ apps, running?, name?, size? }` (the `apps` mod with a
kept list of bundle ids or patterns; `running: true` also takes in the
running apps no section keeps, and only the first such section does),
`{ items }` (small item mods), and `{ mod, props?, name?, size? }`, the
general form the other two are short for. An app shows once, in the first
section that keeps it. Apps and items sections fit what they hold, up to
`size`; a mod section takes its mod.json `length` (points at the standard
icon size, scaled with the icon size) unless `size` overrides it; the
running section takes what's left. Dragging, Keep in Rail and Remove from
Rail act on the app's own section. The `small_icons` "storeys" layout is
dropped (row and wrap stay).

Without `sections`, the rail builds today's from `windows.pinned`,
`pinned_size` and `items`, which it goes on reading and writing; nothing
rewrites settings.json. Once `sections` is set, it's the source of truth
and the old keys are superseded. A spaces provider is placed as a mod
section like any other; only the default places it by itself.

## Why

0.1 has to show that mods live inside mods, so that adding spaces in 0.2
means placing a mod in the rail, not changing it. With fixed pinned,
running and items parts, every new kind of thing in the rail meant rail
code. As a list of mods, no section is special, and an agent configuring
the rail edits one list.

## Considered

- **Migrate settings.json to `sections` on first launch.** Simpler code,
  but rewrites Robb's file, and a value rewritten as a whole loses the
  comments inside it.
- **Sections as fixed kinds only (no general `mod` form).** Smaller, but
  then the spaces strip in 0.2 needs rail code again.
- **A running part as a section of its own.** Clearer in the list, but
  today's split (pinned, a line, running, sized by dragging the line) is
  one unit: Keep in Rail needs a list for the running apps to go to.

## Costs

- Writing a section's list or size rewrites the whole `sections` value:
  comments inside it are lost (comments around it stay).
- The apps and app-menu mods now write the `rail` block as well as
  `windows`; the menu gets its edit worked out when it opens.
- Patterns make dragging approximate: a dragged app becomes an exact id,
  and one a pattern keeps can't be removed except by editing the pattern.
- The section-size drag counts a pattern as one row.
- Mods can't import each other, so `sectionsSet` and what an apps section
  is live in both rail.js and apps.js (a test checks they agree), and the
  sections check exists in Rust too, for the log and Preferences.
