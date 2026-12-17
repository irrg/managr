# 0001. Managr is signal management; the rail is one surface

2026-12-09 (restated 2026-12-14). Accepted.

## Decision

Managr's job is to show what's going on in your apps and what wants you:
signals. Its core is the integrations, the signal bus, the window manager
and mods, none tied to one surface. The rail (apps and spaces on a screen
edge) is the surface that ships first; it's an example, not the concept.
Everything in the core has to work without it.

## Why

Window managers and Docks show that an app has a window or two. The work
people care about is inside the apps: an agent waiting on an answer, a
message, a calendar event about to start. Built around a surface, Managr
would be another Dock; built around signals, any surface can show them.

## Considered

- **A signals inbox as the product** (the first version, a herdr mod). It
  proved the premise, but a list you go and look at is easy to forget.
- **The rail as the product.** It's what people see, so it's tempting to
  build everything into it. That's what the Rust Rail became, and it's why
  it was retired (see 0012).

## Costs

- Each new surface has to be built from the same pieces rather than
  borrowing the rail's.
- The rail can't take shortcuts into the core that other surfaces can't.
