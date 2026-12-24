# managr/ui: the default theme and components

- `managr.json` is the default theme, in the format of decision 0036. It replaces `app/theme/managr.json`.
- `loud.json` is a partial theme for testing. If anything still looks like Managr under it, it isn't reading a token.
- `t` is `theme()` and `c` is `theme().component`. Sizes are in points.

## 1. What changes in the theme

### Roles to add (17)

| Role | For |
|---|---|
| `field` | Inside of a text field |
| `disabled` | Text and icons of something that can't be used |
| `focus` | Keyboard focus ring |
| `control`, `controlHover` | A quiet button's fill, at rest and hovered |
| `accentHover` | A primary button's fill, hovered |
| `danger` | Error and destructive text and icons |
| `warning` | Warning text and icons |
| `chartA`, `chartB` | Chart marks: the first series and the second |
| `iconBlue`, `iconGreen`, `iconOrange`, `iconPurple`, `iconTeal`, `iconGray` | Icon tile fills. Roles, because `theme()` gives mods no primitives |
| `onIcon` | The glyph on an icon tile; the knob of a switch that's off |

No role is dropped or renamed.

### Roles whose meaning settles

| Role | Now |
|---|---|
| `surface` | Cards, menus and windows: slightly grey in light mode, so the white groups on it show |
| `column` | Same value as `surface`. Kept for the code that reads it; new mods use `surface` |
| `raised` | The solid box that holds rows. Was a see-through wash |
| `input` | Outline of a field, track of a switch that's off, a window's close button. Darker than `border`, because these have to be seen |
| `hover` | A see-through wash. Was the same as `border` |
| `selected`, `tile` | Same value: the wash behind the rail's current item, the current sidebar row, or a pressed row |
| `accent` | The primary button and a switch that's on |
| `solid` | A window's close button under the pointer. Primary buttons now use `accent` |
| `alert` | A badge for what wants you. Never errors, which use `danger` |
| `quiet` | Light enough to show on the dark rail, dark enough for `onAlert` text |

### Component tokens to add

| Component | New tokens |
|---|---|
| `row` | `actionHeight`, `tallHeight` |
| `button` | `largeHeight`, `largeRadius`, `gap` |
| `section` | `headingGap`, `radius`, `paddingY` |
| `tile` | `barHeight`, `closeSize`, `sidebarWidth`, `sidebarInset`, `sidebarRadius` |
| `line` (new) | `width` |
| `focus` (new) | `width`, `gap` |
| `icon` (new) | `size`, `smallSize`, `largeSize`, `tileSize`, `tileGlyph`, `tileRadius` |
| `switch` (new) | `width`, `height`, `radius`, `knobWidth`, `knobHeight` |
| `field` (new) | `height`, `radius`, `paddingX` |
| `badge` (new) | `height`, `radius`, `paddingX`, `dot` |
| `rail` (new) | `radius`, `padding`, `gap`, `dot` |

### Primitives

- `gray` is renumbered, with steps 150, 550 and 850 added. New groups: `black`, `amber`, `orange`, `purple`, `teal`, `blueA`. `slate` is gone.
- `radius` gains `4xl` (18) and `full` (999). `space` gains `10` (20).
- Type: `title` is 15 (was 17), `label` is 13/500 for text on controls (was 12/400), `caption` is 10/600 for badges (was 400).

### In the code

- `ROLES` (the `palette!` list) and `COMPONENTS` in `theme.rs` need the names above. Until then Managr reads `managr.json` but ignores the new names, and `managr check` rejects a theme that uses them.
- The tests and `test/fixtures/theme.json` compare against the old look, so they need new values.
- `mods/drag-ghost/main.js` and `mods/apps/main.js` use `t.column` as a text colour. In drag-ghost it sits on `t.alert`, so it should be `t.onAlert`; check what's behind the one in apps.
- `herdr_compat.rs` passes `raised` to herdr's mods. It's solid now, so check them.

## 2. Rules

1. A mod writes no colour, size, radius or font of its own. It reads `theme()`.
2. **Heights are minimums.** Use `.min_h()`, not `.h()`, so a theme with bigger text makes a row taller instead of clipping it.
3. Line height is 1.25 times the text size, rounded.
4. `done`, `warning`, `danger`, `working`, `blocked` and `idle` colour text and icons, never fills, and always sit beside a word.
5. One `primary` button per view.
6. Text lines up. A row pads itself by `row.paddingX`, and titles, headings and notes outside a group pad themselves by the same amount.
7. Sentence case for text, Title Case for buttons. A label ends in "…" when it leads to more steps.
8. A component is a shortcut. Drawing the same elements with the same tokens must look identical.

Light and dark need no code: every colour below is a role, and `theme()` gives the right side.

**One mod's own look** is a scoped override, never a new token:
```json
{ "mods": { "wifi": { "component": { "row": { "height": 32 } } } } }
```

## 3. Components

Anything that's clicked needs an `id`. Rows and buttons that aren't clickable have no hover or pressed state.

### card(options, ...children)

A popover's body. `card(...children)` works too.

| Option | |
|---|---|
| `title` | text: the thing itself (the network's name), not the mod's |
| `subtitle` | text |

| Part | Tokens |
|---|---|
| Box | `t.surface`, `t.border` at `c.line.width`, `c.card.width`, `.radius`, `.paddingX`, `.paddingY`, gap `c.section.gap` |
| Title | `type.headline`, `t.fg`, padding `c.row.paddingX` at the sides, `space["2"]` on top |
| Subtitle | `type.footnote`, `t.muted`, `space["1"]` below the title |

States: none. In a window, use the same children without the box; the window has its own fill and padding.

### section(options, ...rows)

Rows in a rounded group, with a line between each.

| Option | |
|---|---|
| `heading` | text above the group |
| `note` | text below it |

| Part | Tokens |
|---|---|
| Group | `t.raised`, `c.section.radius`, padding `c.section.paddingY` top and bottom, none at the sides |
| Line | `t.border`, `c.line.width` high, inset `c.row.paddingX` at both ends. If the rows have icons, the left inset is `c.row.paddingX` + the icon + `c.row.gap` |
| Heading | `type.headline`, `t.fg`, `c.section.headingGap` above the group |
| Note | `type.footnote`, `t.muted`, `c.section.headingGap` below the group |

Lines go between rows, never first or last. Sections are `c.section.gap` apart. States: none.

### row(label, value, options)

Every line in a card, list, menu or sidebar.

| Option | |
|---|---|
| `subtitle` | text under the label |
| `icon` | an icon's name, or an `iconTile()` |
| `action` | an element at the end: `button()`, `iconButton()`, `toggle()`, `badge()`, or a chevron |
| `muted` | draws the label in `t.muted` too |
| `danger` | draws the subtitle in `t.danger` |
| `current` | the chosen row of a sidebar |
| `disabled` | |
| `id`, `onClick` | makes the whole row clickable |

| Part | Tokens |
|---|---|
| Box | `c.row.paddingX`, `.gap`, `.radius` |
| Height | `c.row.height`; `actionHeight` with a button or toggle; `tallHeight` with a subtitle |
| Label | `type.body`, `t.fg` |
| Value | `type.body`, `t.muted`, right-aligned, truncated |
| Subtitle | `type.footnote`, `t.muted` |
| Icon | `c.icon.size`, `t.fg` |

| State | Fill | Label and icon |
|---|---|---|
| Rest | none | `t.fg` |
| Hovered, if clickable | `t.hover` | same |
| Pressed, if clickable | `t.selected` | same |
| Current | `t.selected` | same; no hover |
| Disabled | none | `t.disabled`, value too; not clickable |

A row with a toggle toggles when any part of it is clicked. To pick one of several inside a group, lead with a `check` icon in `t.focus`, not `current`.

```js
export function row(label, value, o = {}) {
  const t = theme(), c = t.component, r = c.row, live = o.onClick && !o.disabled && !o.current;
  const ink = o.disabled ? t.disabled : o.muted ? t.muted : t.fg;
  const height = o.subtitle ? r.tallHeight : o.tall ? r.actionHeight : r.height;
  return h_flex()
    .when(o.id, (el) => el.id(o.id))
    .min_h(height).px(r.paddingX).gap(r.gap).rounded(r.radius)
    .items_center()
    .text_size(t.type.body.size).font_weight(t.type.body.weight).text_color(ink)
    .when(o.current, (el) => el.bg(t.selected))
    .when(live, (el) => el.hover((s) => s.bg(t.hover)).active((s) => s.bg(t.selected)).on_click(o.onClick))
    // …icon, then label and subtitle in a v_flex().flex_1().min_w(0), then value, then action
}
```
`o.tall` stands for "the action is a button or toggle". A component can't look inside an element it's given, so either `button()` and `toggle()` tell it, or the caller does.

### button(label, options)

| Option | |
|---|---|
| `id`, `onClick` | |
| `kind` | `"quiet"` (default), `"primary"`, `"destructive"`, `"link"` |
| `large` | for the last action in a card or form |
| `icon` | an icon after the label: `chevrons-up-down` opens a list of choices, `arrow-up-right` leaves Managr |
| `disabled` | |

Tokens: `type.label`; `c.button.height`, `.radius`, `.paddingX`, `.gap`; `largeHeight` and `largeRadius` when large; icon `c.icon.smallSize`. A link has no fill or side padding.

| Kind | Rest | Hovered, pressed | Text |
|---|---|---|---|
| quiet | `t.control` | `t.controlHover` | `t.fg` |
| primary | `t.accent` | `t.accentHover` | `t.onAccent` |
| destructive | `t.control` | `t.controlHover` | `t.danger` |
| link | none | none | `t.fg` |

Disabled, any kind: fill `t.control` (a link has none), text `t.disabled`, no hover, not clickable.
Destructive acts on the second click: the first changes the label to name the act ("Remove Mod").

### iconButton(icon, options)

For Copy and similar, inside a row. Options: `id`, `onClick`, `label` (what it does, for accessibility), `disabled`.
Icon `c.icon.smallSize` in `t.muted`, centred in a box `space["10"]` square, radius `t.radius.sm`.
Hovered `t.hover`, pressed `t.selected`, disabled `t.disabled`. After copying, show `check` in `t.done` for 1.5 seconds.

### toggle(on, options)

Options: `id`, `onChange(on)`, `disabled`. Named `toggle` because `switch` is a reserved word.
Tokens: `c.switch.width`, `.height`, `.radius`, `.knobWidth`, `.knobHeight`. The knob's inset is `(height - knobHeight) / 2`.

| State | Track | Knob |
|---|---|---|
| On | `t.accent` | `t.onAccent`, at the end |
| Off | `t.input` | `t.onIcon`, at the start |
| Disabled | `t.control` | `t.disabled` |

No hover or pressed state.

### badge(count, options)

`count` is a number, or `true` for a dot. Option `kind`: `"alert"` (default, wants you) or `"quiet"` (has news).
Fill `t.alert` or `t.quiet`, text `type.caption` in `t.onAlert`. `c.badge.height` is also the minimum width; `.paddingX`, `.radius`; a dot is `c.badge.dot`.
Over 99 reads `99+`. Zero draws nothing. States: none.

### iconTile(icon, color)

`color`: `"blue"`, `"green"`, `"orange"`, `"purple"`, `"teal"`, `"gray"` (default).
Fill is that `icon…` role; glyph `c.icon.tileGlyph` in `t.onIcon`; box `c.icon.tileSize`, radius `c.icon.tileRadius`.
For Preferences, onboarding and permission lists; leave it out of data cards. States: none.

### field(input, options)

`input` is an `InputState`, made in `init()`. Options: `label` (always give one), `message`, `error`, `disabled`.

| Part | Tokens |
|---|---|
| Label | `type.footnote`, `t.muted`, `space["2"]` above the box |
| Box | `t.field`, outline `t.input` at `c.line.width`, `c.field.height`, `.radius`, `.paddingX`, text `type.body` in `t.fg` |
| Placeholder | `t.dim` |
| Message | `type.footnote`, `t.dim`, `space["2"]` below |

| State | Outline | Message |
|---|---|---|
| Rest, hovered | `t.input`, `c.line.width` | `t.dim` |
| Focused | `t.focus`, `c.focus.width`; take the difference off the padding so text stays put | `t.dim` |
| Error | `t.danger`, `c.line.width` | the error, in `t.danger` |
| Disabled | `t.border`, text `t.disabled` | `t.dim` |

### state(options)

An empty or error state. Options: `icon`, `title`, `hint`, `action` (a quiet button), `error`.
Centred column, padding `space["10"]`, gap `space["2"]`, and `space["4"]` above the action.
Icon `c.icon.largeSize` in `t.dim`, or `t.danger` for an error; title `type.label` in `t.fg`; hint `type.footnote` in `t.muted`.
If only part of a card is missing, keep the rest and explain in place, as the Wi-Fi card does without Location.

### permission(name, options)

A `row()` with an icon tile, the reason as its subtitle, and one of four endings.

| Option | |
|---|---|
| `icon`, `color` | for the tile |
| `why` | the reason. Always shown |
| `state` | see below |
| `primary` | makes Allow the primary button, when it's the point of the card |
| `onAllow`, `onSettings` | |

| `state` | Ending |
|---|---|
| `"needed"` | button "Allow" |
| `"allowed"` | `check` and "Allowed", `type.footnote` in `t.done` |
| `"later"` | "When needed", `type.footnote` in `t.dim` |
| `"denied"` | button "Open Settings…" |

### choice(picture, options)

One of two or three pictures to pick from: the rail's edge, the Dock. The whole tile is clickable.

| Option | |
|---|---|
| `label`, `subtitle` | the subtitle says what happens if you pick it |
| `chosen`, `id`, `onClick` | |

| Part | Tokens |
|---|---|
| Tile | padding `space["4"]`, gap `space["3"]`, radius `t.radius.md`; tiles share the width equally |
| Picture | `t.field`, radius `t.radius.sm`, 36 high, or 68 with a subtitle |
| Label | `type.body` in `t.muted`, or `t.fg` if it has a subtitle |
| Subtitle | `type.footnote`, `t.muted` |

| State | Picture's outline | Mark for the rail | Label |
|---|---|---|---|
| Rest | `t.input`, `c.line.width` | `t.dim` | as above |
| Chosen | `t.focus`, `c.focus.width` | `t.accent` | `t.fg`, weight 600 |
| Hovered | as at rest, tile filled `t.hover` | same | same |

Only the chosen one is marked. Never put a check mark on the others.

### Focus

With the keyboard only: a ring in `t.focus`, `c.focus.width` thick, `c.focus.gap` outside the control. Its radius is the control's plus both (0 stays 0). It's laid over, so nothing moves.
`.focus()` styles the control itself, so a separate ring needs the view to know what has focus. If that's too much for a component, give the control a `t.focus` border instead.

## 4. The titlebar mod

`c.tile.barHeight` high, padding `c.tile.padding` at the sides, no line below. Fill `t.surface`, the window's own.
Left: the close button, a `c.tile.closeSize` circle with a 24 square click area. Centre: the mod's icon at `c.icon.tileGlyph` and its title in `type.headline`, `space["3"]` apart. Everything but the button drags the window; a long title truncates.

| State | Close button | Icon and title |
|---|---|---|
| In front | `t.input` | `t.fg` |
| In the background | `t.border` | `t.dim` |
| Pointer on close, either way | `t.solid`, with an `x` 10 across in `t.onSolid` | no change |
| Pressed | the same | no change |

The `x` shows only while the pointer is on the button, and the button works on the first click even when the window is in the background. `is_window_active()` says whether the window is in front. Below the bar, content is padded by `c.tile.padding` at the sides and bottom, none on top.
From 560 wide, put sections in two equal columns, `c.section.gap` apart. Charts take extra height; rows don't.

**A sidebar** is a panel inside the window: `c.tile.sidebarWidth`, set in by `c.tile.sidebarInset`, `c.tile.sidebarRadius`, fill `t.rail`, outline `t.border`. Its rows are `row()` with `current`.

macOS rounds the window's corners, so there's no token for that.

## 5. The rail

- Fill `t.rail`, outline `t.border` at `c.line.width`, `c.rail.radius`, `.padding`, `.gap`.
- `c.rail.radius` overlaps the rail's `surface.radius` setting. The token should be that setting's default; a person's own setting still wins.
- **Shadow:** `shadow_md()` in place of `shadow_lg()`. It's the only shadow in the design. The elements only have preset shadows, so a theme can't restyle it; the `shadow` setting still turns it off.
- Icon size stays a setting, not a token.

| Item | Drawn as |
|---|---|
| Not running | no dot |
| Running | dot `c.rail.dot` in `t.dim`, beside the icon |
| Frontmost | dot in `t.fg` |
| Working | `loader` at `c.icon.smallSize` in `t.fg`, on a `t.rail` circle, lower corner |
| Has news | `badge(n, { kind: "quiet" })`, upper corner |
| Wants you | `badge(n)`, upper corner; replaces the quiet one |
| Current card | `t.selected` behind the glyph |

## 6. Setup

Three steps in one card beside the rail: **Rail**, **Windows**, **Dock**. The card is 348 wide, set as a scoped `card.width` for the setup mod, and moves with the rail. It opens on first launch, and from Preferences › Rail.

**Every step**
- On top: the step names in `type.footnote`, `t.dim`; the current one in `t.fg`, 600; a `check` before finished ones. "Set Up Later" at the end closes the card, keeps what's chosen so far, and leaves the Dock alone.
- Title in `type.title`, then one sentence in `type.body`, `t.muted`.
- At the bottom: Back, then one primary button that names what comes next.
- Notes about new features never show on first launch, only after an update.

**Rail.** Choosing an edge moves the real rail at once. The default is the Dock's edge.

**Windows.** Since macOS 27.3 this permission is called System & App Protection Override. The app has to be added by hand and confirmed in several steps, so the card lists them before System Settings opens.

| State | When | Card |
|---|---|---|
| Needed | not allowed | the three steps, "Open System Settings", "Not Now" |
| Waiting | System Settings was opened | the same card, "Waiting for macOS", "Open Again". It has to stay visible over System Settings |
| Only some apps | the person picked Choose Apps | how to remove Managr and add it again |
| Needs a restart | allowed, but not in effect | "Restart Managr", which comes back to this step |
| Allowed | in effect | "Next: Dock" |
| Skipped | Not Now or Set Up Later | apps still open from the rail. The gear gets a quiet dot, never an alert, and leads back here |

**Dock.** Two choices, Keep and Hide. Keep is the default. Hiding saves the Dock's own setting and puts it back when it's turned off or Managr quits, without asking.

**Finished.** Three things to know, then Done. "Write a Mod with AI…" opens that page of Preferences.

Nothing else is asked for here. Calendars, Location, Automation and Screen Recording are asked for where they're used, by a row that says what you'd get.

**To check in the code**
- `permissions.rs` calls `AXIsProcessTrusted()`. Others report that it also returns true after Choose Apps, so "Only some apps" would look allowed. One project checks with `kAXTrustedCheckOptionTargetBundleIdentifier` and the all-applications target instead. Test this on 27.3.
- Test that its link (`Privacy_Accessibility`) still opens the right page; Accessibility is now a separate one.
- Its title, "Accessibility", should become "Window access".
- Find out whether a restart is still needed. If not, drop that state.
- The Windows card's three steps are for macOS 27.3 and later. On 26 to 27.2 the permission is one switch, so the card shows a single step, "Turn on Managr", and no note about the warning. "Only some apps" can't happen there. The page is called "Accessibility" on 26 and "Device Control and Data Access" on 27.0 to 27.2. Decision 0009 (26 and 27) can stand. If 26 is ever dropped, delete this branch and raise the minimum to 27.3, not 27.0.

## 7. Preferences

- Pages: Rail, Mods, Theme, Permissions, Write Mods with AI. Each has a title and one line under it.
- The top bar's close button sits in the sidebar, in place of the red, yellow and green ones.
- A mod's row opens the mod's own page. Settings live there, never in one long list. Its permissions show there too, next to what they're for.
- A setting that depends on another is disabled until the other is on.
- A switch reads as "on means it's happening". Off is grey, never red.
- "Reset…" on Permissions clears what macOS remembers, then asks again.

## 8. Charts

Drawn by the mod. Bars in `t.chartA`; a second series in `t.chartB`. Zero is a 2 high mark in `t.border`. In the Wi-Fi card, download is `chartA` and upload is `chartB`.
The colours are for looks, so every chart keeps its label and number. A chart never uses `accent` (it isn't clickable) or `alert` (it doesn't want you). The Wi-Fi card uses 30 bars, 2 apart, up to 28 high. The newest is on the right and matches the number above it.
