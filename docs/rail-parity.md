# Rail parity: the Rust Rail vs rail-next (now retired)

What the Rust Rail (`app/src/main.rs`, `placement.rs`, `popover.rs`,
`drag.rs`, `pointer.rs`, `services.rs`, `ui.rs`) does, and where rail-next
(the `rail-next`, `spaces`, `apps`, `app-menu`, `popover-next`, `tag` and
`drag-ghost` mods) stands, so the Rust Rail can retire. Audited
2026-12-15; updated as items land. None of it has been checked on screen
by Claude: Robb tests the UI.

## Done

- **Settings.** The Rust Rail's own: `side`, `length`, `position`,
  `margin`, `icon_size`, `wide`, `hidden`, `autohide`, `pinned_size`,
  `spaces_size`, `items` (and the rail's `routes`).
- **Layout.** Pinned apps (then running all-spaces apps), this space's
  apps, the spaces, then the items, each section scrolling on its own
  (the spaces slide instead); Rust's lines and spacing.
- **This space's apps.** Pinned to it, windows here, windowless ones last
  used here, Managr's tiles, in the order they were dragged into.
- **Spaces.** Icons from `windows.spaces`, the icon-shaped backdrop, hover
  tags with ⌥1–⌥9, the two-finger swipe, sliding to keep the current one in
  view, the wide row of four.
- **Apps.** Icons at the icon size, routed mods in the icon's place,
  initials when there's no icon, real names when not running, the running
  dot, signal badges, Herdr's agent badge, wide rows that light, the
  Rust Rail's click rules.
- **Dragging.** Apps (reorder, pin, unpin, drag out to remove, with a
  ghost and a gap); the inner edge (icon size in steps, into wide and
  back; a set length scales); the ends (length, in whole icons); the
  section lines (section sizes).
- **Menus.** The app menu as Rust's (windows, Open, Pin/Unpin, Show on
  All Spaces, Show as Tile, Move to, Show in Finder, Hide, Quit); a tile's
  Close.
- **Popovers.** Rust's header and hint, windows on other spaces named,
  tabs, signals, mods, Herdr's agents and Asks; a tag when there's nothing
  else (none when wide); 150 ms delay, instant while one is open; no
  flicker coming back to the icon; item cards for Trash and Preferences;
  rows lit while open.
- **Auto-hide and hidden.** The slide, a 3 pt edge band, 500 ms away,
  staying out while a popover, menu or drag is open; `hidden` hides the
  window.
- **Off the Rail.** The menu bar item, mods' requests, managed spaces,
  where apps were last used, signals settling and Rift's copy of the spaces
  run in `background.rs`, whatever rail is showing. The window engine's
  trouble shows in the wide rail.
- **Popover placement.** Beside a side rail, centered on the row and kept
  on the screen (`fit: "center"`); above a bottom rail, growing up.
- **Window rows.** The `app-window` glyph, the front window lit (from the
  window server, `frontWindow()`, else the engine's focus).
- **Rail item fallback.** One that fails to load shows its mod's icon.
- **A mod's surface in a card.** Framed by its radius, edge and shadow.
- **Cut off.** Fitted pop-ups ask again if the window moved under them,
  and stay unseen until drawn at their size (Robb confirmed).
- **On screen.** Every fitted pop-up (popovers, menus, tags) slides back
  onto the screen if it would run off.
- **Whole icons.** The rail shortens so this space's apps end on a whole
  icon, measured with `on_size_change`, as the Rust Rail's.
- **Rift.** `setGaps()` (moot while Rift floats); floating keeps open
  windows' frames (fixed in the fork).

## Left

Nothing: rail-next matches the Rust Rail. Robb's notes below are next.

## Decided

- **Badges** (Robb: match Rust). The Rust Rail's 14 pt pill on the icon
  box's corner, red when urgent, else dark grey, white 9 pt digits, with
  the bus's count only (no Dock fallback). `theme()` gained `quiet` and
  `onAlert` for it.
- **Look** (Robb: yes). rail-next reads the `rail` surface (`surface()`,
  your overrides included) and draws it as the Rust Rail does without
  glass: a solid fill, its radius, the palette's border for `edge`, a
  shadow for `shadow` (GPUI's `shadow_lg`, the nearest preset to Rust's).
  Tint only applies over glass. The window has 24 pt of clear room around
  the rail for the shadow, as the Rust Rail's does, and clicks pass
  through it.
- **Hover and current colors** (Robb: fine for now). One `tile` color.

## Retired

On 2026-12-15 (Robb: "i think we can retire Rust Rail"). rail-next is now
`rail` and popover-next is `popover`, with the Rust Rail's settings (its
`rail` and `popover` blocks; the `rail-next` block is no longer read).
Managr opens the rail mod at launch. The Rust Rail's code is gone
(`main.rs`'s Rail, `placement.rs`, `popover.rs`, `drag.rs`, `pointer.rs`,
`services.rs`, `items.rs`, `swipe.rs`, the glass in `pin.rs` and the
palette), and with it `popoverWindow()`: the popover gives the window
mod `props().window`. Pinned apps are still seeded from the Dock the
first time, at launch. What's under "Left" carries on in the mods.

## Robb's notes, for after the port

Collected as they come up; worked through once rail-next matches the Rust
Rail.

- Trash's dot sat further from its icon than on the Rust Rail (rail items
  were given the rail's thickness as their width, not the icon's).
  *Fixed in passing: items now get an icon-sized box.*
- The inner edge lights up on hover but shows no resize cursor.
  *Fixed: macOS ignores a background app's cursor, and Managr is never
  active; it now may set it (`SetsCursorInBackground`). Robb confirmed.*
- With auto-hide on, resting the pointer on the screen's edge made the rail
  come and go over and over (the edge, in its margin, counted as away).
  *Fixed: the edge beside it counts as on it.*
- On a left rail, move the running dot and the icons a little to the right.
  (Robb will test in more detail once the old rail retires.)
  *Done: the dot where the Rust Rail had it (round(icon × 0.15) in from
  the rail's edge), and a left rail's icons 2 pt right (`LEFT_NUDGE`).*
- Switching spaces feels blinky: fade or move the icons that are only in
  one of the two spaces, so it feels smoother.
  *Done: apps new to the space fade in (120 ms) and gone ones just go, so
  the rest move once (growing and shrinking felt like icons flying off),
  and the section follows a switch within 33 ms instead of up to a second
  later.*
