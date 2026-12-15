# Rail parity: the Rust Rail vs rail-next

What the Rust Rail (`app/src/main.rs`, `placement.rs`, `popover.rs`,
`drag.rs`, `pointer.rs`, `services.rs`, `ui.rs`) does that rail-next (the
`rail-next`, `spaces`, `apps`, `app-menu` and `popover-next` mods) doesn't
yet, so the Rust Rail can retire. Audited 2026-12-15. Tick items off as
they land.

## Layout and sections

- [ ] **Order.** Rust: pinned apps, line, this space's apps, line, spaces,
  line, items, top down (left to right on the bottom). rail-next: spaces
  first, then pinned, then every unpinned running app.
- [ ] **Each section scrolls on its own.** Rust: pinned apps, this space's
  apps and the spaces each scroll separately; items never scroll.
  rail-next: one scroller around everything but the items.
- [ ] **This space's apps, not all running apps.** Rust shows apps pinned to
  this space (running or not), apps with windows here, and windowless
  running apps last used here (`last_space`). rail-next shows every
  unpinned running app. *(In progress: `holds: "space"` and `lastSpaces()`,
  not built yet.)*
- [ ] **All-spaces apps.** Running apps in `windows.all_spaces` come right
  after the pinned ones. *(In progress, same change.)*
- [ ] **Tiles.** Managr's own tile windows on this space show as rows among
  this space's apps, with the tile mod's icon. Click focuses, right-click
  offers Close, and they're draggable within the order.
- [ ] **Saved order.** Unpinned apps and tiles keep the order you drag them
  into (`order.rs`, state.json).
- [ ] **Section sizes.** `pinned_size` and `spaces_size`: dragging the line
  after the pinned apps, or the one before the spaces, sizes that section
  in whole rows. One row at least; past all rows it goes back to fitting.
- [ ] **Whole icons.** The apps area trims the rail's length so overflowing
  apps end on a whole icon, the same on every space.
- [ ] **Line style.** Lines inset from the edges, the text color at 18%.
  The bottom rail's lines are 12 pt shorter than an icon.
- [ ] **Spacing.** Rows are `icon + icon/20` apart. There's 6 pt at the top
  of a side rail and 12 pt at the end. On the bottom there's `(rail − icon)/2`
  padding on both ends.

## Spaces

- [ ] **Icons.** Each space shows its icon from `windows.spaces[].icon` (a
  Lucide name, or any text), falling back to its number. rail-next shows
  numbers only.
- [ ] **Look.** An icon-sized tile with a rounded, icon-shaped backdrop.
  It's filled for the current space and lights on hover.
- [ ] **Hover tag.** Hovering a space names it, with its shortcut (⌥1–⌥9).
- [ ] **Swipe.** A two-finger swipe on the spaces switches to the next or
  previous space (`swipe.rs`). The list slides to keep the current space in
  view and is never scrolled by hand.
- [ ] **Wide.** The spaces sit side by side in a row of 4 that slides, with
  the items in a row of their own below.

## Apps

- [x] Icons at the icon size, pinned in order, a running dot on the outer
  edge, brighter for the app in front.
- [x] Signal badges (red if urgent).
- [ ] **Badge look.** Rust shows a 14 pt pill, red or a dark grey, with
  white 9 pt text at the box's corner. rail-next uses the Dock's 16 pt badge
  in theme colors. Rust shows the bus's count only and ignores Dock badges.
  Decide which to keep.
- [ ] **Herdr.** Herdr's icon gets an agent-state badge (blocked, error,
  working). Its popover lists agents and terminals, signals from herdr
  terminals and herdr's Asks panel.
- [ ] **Click.** Rust focuses the window here. Failing that, a pinned app's
  window from another space is brought here, and an unpinned one's space is
  switched to. With no window, the app is opened (the reopen event).
  rail-next only calls `activateApp`.
- [ ] **No image.** An app with no icon shows its initials on a colored
  square.
- [ ] **Names.** A pinned app that isn't running shows its real name
  (`pinned::app`), not the end of its bundle id.
- [ ] **Wide rows.** The whole row lights on hover and while its popover is
  open. The label is the text color for the focused app, else muted, and
  sits 20 pt clear of the running dot.
- [ ] **Lit while open.** The icon's row stays highlighted while its popover
  or menu is open.

## Dragging apps

- [ ] Drag to reorder pinned apps, or this space's apps and tiles.
- [ ] Drag from this space's apps into the pinned group to pin, and from
  the pinned group into this space's apps to unpin.
- [ ] Drag a pinned app out past the inner edge to remove it. The ghost
  shows "Remove".
- [ ] A gap opens where the app would drop, and the lifted app leaves its
  place.

## Rail item rows (Trash, Preferences)

- [x] At the end, never scrolled, after a line.
- [ ] **Hover card.** Hovering opens the item's card, drawn by its mod (or
  just its title). A click opens it at once.
- [ ] **Fallback.** An item that fails to load shows its mod's icon (or
  "blocks"), so the rail stays whole.

## Popovers

- [x] App popover: signals, then the mod (window preview) or tabs or
  windows, closing when the pointer leaves.
- [x] Nothing to show: only the name, as a tag. *(Built, not installed
  yet.)* Rust opens a full popover only with a mod, signals, or (with
  windows) a browser or several windows; otherwise it's a tag.
- [ ] **Header.** The title is bold, with a "· window title" when the
  preview shows a window. A hint gives "N windows" or "N tabs" ("…" while
  tabs load), and is hidden when a mod draws. Clicking the title does what
  clicking the icon does.
- [ ] **Window rows.** A space name as subtitle for windows on other spaces,
  the front window marked, and glyphs (`items::windows`).
- [ ] **Timing.** 150 ms hover delay (rail-next: 200). Once one is open,
  moving to another icon switches at once.
- [ ] **Placement.** Lined up with the hovered row's middle, clamped to the
  window. Above the rail on the bottom.
- [ ] **Wide.** The tag isn't shown for an app the wide rail already names.
- [ ] **Mod's surface.** A mod's own `surface` (radius and inset) frames it
  in the card.
- [ ] **Flicker.** Moving from a popover back to its icon opens it again.
  *(Known gap.)*
- [ ] **Cut off.** A popover was cut off at the bottom ("No windows"), so
  the fitted height can come out short. Check again with full popovers.

## Right-click menu (app-menu)

rail-next offers Show/Bring Forward, Hide, Quit and Move to (space). Rust
offers:

- [ ] The app's windows first (click to focus).
- [ ] Open \<name\> when it's not running.
- [ ] Pin Application / Unpin Application (to all spaces, or to this
  space).
- [ ] Show on All Spaces (check mark when on).
- [ ] Show as Tile, for apps with a mod of their own (Music, Calendar).
- [ ] Move to \<space\>, which also pins the app to that space. Rust leaves
  out the space it's already pinned to.
- [ ] Show in Finder.
- [ ] Hide and Quit (when running).

## Size, length and placement

- [x] `side`, `length`, `position`, `margin`, `icon_size`, `wide`,
  `hidden`, `autohide`, `items`.
- [ ] **Length handles.** Drag the rail's ends to set `length`, from the
  free end(s): one end at start or end, both when centered. It moves in
  whole icons.
- [ ] **Edge drag to wide.** On a side, dragging past the largest size goes
  wide, and dragging back in goes narrow again (`resized`).
- [ ] **Length scales.** A set length scales with the icon size when it
  changes, so it keeps the same icons.
- [ ] **Saving the standard size.** Dragging to the standard size (40)
  saves null.
- [ ] **Resize cursors.** The handles show ResizeLeftRight or
  ResizeUpDown cursors.

## Auto-hide and visibility

- [x] Hides after the pointer leaves and returns at the edge.
- [ ] **Slide.** Rust slides it in and out, a quarter of the way every
  33 ms. rail-next jumps.
- [ ] **Timing.** A 3 pt edge band and 500 ms away. rail-next uses 2 pt
  and 600 ms.
- [ ] **Popover open.** The rail stays out while its popover is open.
  rail-next hides behind an open popover.
- [ ] **Off-screen.** `hidden` truly hides the window (`set_visible`).
  rail-next moves it off-screen.

## Window manager and system

- [ ] **Rift gap.** Rift keeps room for the rail: thickness plus 2× margin
  on its edge, none when hidden or auto-hiding (`rail_gaps`). *(In progress:
  `setGaps()`, not built yet.)*
- [ ] **last_space.** Kept up to date by the Rust Rail
  (`services.rs`: `observe` on each Rift update). It needs to move to a
  service of its own before the Rust Rail goes.
- [ ] **Signals settle.** An app's finished signals settle when it comes to
  the front (`pointer.rs`). This also has to move out of the Rail.
- [ ] **Menu bar.** The menu bar item's spaces, "Hide Rail / Show Rail"
  and tiles come from the Rail's render (`menubar::update`), and
  ToggleRail flips the Rail's `hidden`. This needs a home that doesn't
  depend on the Rust Rail.
- [ ] **Rift config.** Editing settings re-syncs Rift's config from the
  spaces (`sync_rift_config` in `reload_settings`). It needs to move out
  too.
- [ ] **Window engine error.** The Rust Rail shows the window engine's
  start error, when there is one.
- [ ] **Start-up gap.** At launch the Rust Rail sets the gap before Rift
  starts; rail-next sets it once it draws.

## Look

- [ ] **Rust's surface.** Glass by default (Liquid Glass, tint 0.2), radius
  12, a bright edge and a shadow, from the `rail` mod's `surface`.
  rail-next is a flat 90% fill with no shadow. The no-glass rule applies to
  mod surfaces, so the question is whether rail-next reads `surface`
  (radius, edge, shadow, tint) without the glass.
- [ ] **Theme colors.** Rust uses `tile_current` and `tile_hovered`
  backdrops, `line_color`, and text in the theme's fg, muted and dim.

## Things rail-next does that Rust doesn't

- Routes and items are mods inside a mod, keyed per window.
- Popovers are their own surfaces (fitted, clamped to the screen).
- The app badge falls back to the Dock's badge.

## Robb's notes, for after the port

Collected as they come up; worked through once rail-next matches the Rust
Rail.

- Trash's dot sat further from its icon than on the Rust Rail (rail items
  were given the rail's thickness as their width, not the icon's).
  *Fixed in passing: items now get an icon-sized box.*
- The inner edge lights up on hover but shows no resize cursor.
- With auto-hide on, resting the pointer on the screen's edge made the rail
  come and go over and over (the edge, in its margin, counted as away).
  *Fixed: the edge beside it counts as on it.*
- On a left rail, move the running dot and the icons a little to the right.
  (Robb will test in more detail once the old rail retires.)
