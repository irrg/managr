# Writing a Managr mod

**Mod spec 0.5**

This is everything needed to write a Managr mod from scratch, without reading Managr's code. It is written to be handed to a person or a language model as the whole brief.

Managr does signal management for macOS: it reads what's going on in your apps and what wants you. Everything it shows is drawn by mods. The surface it ships with is the rail: a thin bar on any edge of the screen with your apps (Dock-style, running dots and badges), your spaces, and items such as Trash and Preferences. A **mod** is a small piece of UI written in JavaScript that Managr draws in one of its **places**:

| Place | What it is | Typical size |
| --- | --- | --- |
| `rail` | In place of an app's icon in the rail | 40 × 40 |
| `popover` | The card that opens when you hover an app in the rail | 276 wide, height up to you |
| `tile` | A window of its own, among your other windows | Fits your content first, then whatever the window is resized to |

Mods run in herdr's mod runtime: QuickJS driving GPUI, Zed's native UI framework. There is no DOM, no HTML and no CSS. You build an element tree with chained method calls, in the style of Tailwind class names.

## Versions

This spec is versioned, and a mod says which version it was written for (`"spec"` in `mod.json`).

- **0.x (now):** the format is still settling. Any 0.x release may change or remove something, and the changes are listed at the end of this file.
- **From 1.0:** every 1.x release is backwards compatible. A 1.x release only adds; a mod written for 1.0 keeps working in every 1.x. Anything that breaks a mod waits for 2.0.

Managr loads mods written for its own spec or an older one. A mod written for a newer spec still loads, with a note in Preferences and in the log, since it may use something this Managr doesn't have.

## 1. Files

A mod is a folder:

```
my-mod/
  mod.json      required: what the mod is
  main.js       required: the view (not for a stack, or a describer: section 12)
  logic.js      optional: pure functions, testable in Node
```

The folder's name is the mod's name: lowercase, with dashes, such as `pomodoro` or `next-meeting`. Routes and stacks refer to it by that name.

Where mods live:

- **Your mods:** `~/Library/Application Support/Managr/mods/<name>/`. Put new mods here. A mod here with the same name as a built-in one replaces it: Preferences › Mods › Edit a Copy makes one to work on, and Use Built-in moves it to the Trash.
- **Built-in mods:** inside the app, at `Managr.app/Contents/Resources/mods/`. Don't edit these.

Mods reload when you save, once they have loaded. A new folder is picked up the next time a place asks for it.

## 2. `mod.json`

```json
{
  "spec": "0.5",
  "title": "Pomodoro",
  "icon": "timer",
  "launch": true,
  "stack": ["titlebar", "pomodoro"]
}
```

| Field | Required | Meaning |
| --- | --- | --- |
| `spec` | yes | The spec version the mod was written for, as a string: `"0.5"`. |
| `title` | yes | Shown in Preferences and on tiles. Use sentence case: "Next meeting", not "Next Meeting". |
| `icon` | yes | A [Lucide](https://lucide.dev/icons) icon name, such as `timer`, `music` or `calendar`. Shown in Preferences and wherever the mod is listed. |
| `card` | no | For rail items (section 8): `false` shows just the mod's title on hover instead of its card. |
| `launch` | no | `true` if the mod can be opened by itself as a tile (Managr's menu bar item offers to open it). |
| `tile` | no | `{ "width", "height" }` in points: the size its tile opens at. Without it, a new tile fits what the mod draws (468 wide). |
| `surface` | no | How the mod's own box looks. See section 6a. |
| `settings` | no | What the user can change, with defaults. See section 2a. |
| `capabilities` | for some calls | What the mod uses that macOS asks permission for. See section 2b. |
| `writes` | no | Other mods' settings blocks this mod may change with `setSetting(key, value, block)`, such as `["windows"]`. |
| `describes` | no | Makes this mod a describer of menu bar items: their bundle ids, such as `["com.microsoft.OneDrive-mac"]` (`*` as in routes). See section 12. |
| `stack` | no | Makes this mod a stack of others, drawn top to bottom in one tile. Each entry is a mod name, or `herdr:<name>` for one of herdr's mods. A stack doesn't need its own `main.js`. Put `titlebar` first to give the tile a title strip you can drag. |

## 2a. Settings

A mod declares what the user can change under `"settings"` in `mod.json`, each with a default:

```json
"settings": {
  "refresh": { "type": "number", "default": 30, "unit": "s", "min": 5, "title": "Refresh every" },
  "calendars": { "type": "list", "default": [], "title": "Calendars to show, by name; empty shows all" },
  "layout": { "type": "choice", "options": ["compact", "roomy"], "default": "roomy", "title": "Layout" },
  "seconds": { "type": "boolean", "default": false, "title": "Show seconds" }
}
```

| Field | Required | Meaning |
| --- | --- | --- |
| `type` | yes | `boolean`, `number`, `string`, `choice` (one of `options`), `list` (of strings) or `object`. |
| `default` | yes | The value when the user hasn't set one. `null` is allowed and means "none"; say what that does in `title`. |
| `title` | yes | What it does, in plain words, as a comment above the setting. For objects, name each property and what it takes. |
| `options` | for `choice` | The allowed values. |
| `example` | when the default doesn't show what the setting takes (`null`, an empty list, objects missing optional properties) | Shown commented out in place of the default, so the user sees every property it takes. For objects, include every property, optional ones too; then say what the default is in `title`. |
| `unit`, `min`, `max` | no | For numbers. |

The user's values live in `~/.config/managr/settings.json`, one block per mod by its folder name, holding only what they changed:

```json
{
  "rail": { "side": "bottom", "margin": 10 },
  "calendar": { "refresh": 60 }
}
```

Read them with `settings()` from the `managr` module. It returns every key in your schema, defaults filled in. Call it in `render` (it's cheap), so a change shows the next time the mod draws; Managr redraws mods within a second of the file changing. Treat the values as untrusted: the file is hand-edited, so check types and fall back to your default.

A `surface` block in a mod's settings overrides its `mod.json` surface, key by key. That's how users restyle the rail and popovers.

## 2b. Capabilities

A mod declares what it uses that macOS asks permission for, and network facts (which macOS doesn't guard, but are yours). A call that needs a capability the mod hasn't declared is refused with an error saying what to add.

```json
"capabilities": [
  { "name": "automation:com.apple.Music", "why": "Shows what's playing and lets you play and pause from the rail." }
]
```

| Name | Lets the mod call | macOS permission |
| --- | --- | --- |
| `automation:<bundle id>` | `tabs()`, `focusTab()` for that app; `appleScript()` | Automation for that app |
| `automation:*` | the same, for any app | Automation, per app |
| `runCode` | `appleScript()` scripts that hand an app code to run (see below) | None of its own |
| `calendar` | `events()` | Calendars |
| `screenRecording` | `windowImage()` | Screen Recording |
| `menuBar` | `menuBarItems()`, `menuBarDrawn()`, `pressItem()`, `itemMenu()`, `runMenuEntry()`, `appMenus()` | Accessibility |
| `location` | `wifiName()` | Location (macOS gives an app the Wi-Fi network's name only with it) |
| `network` | `wifiInfo()`, `networkRates()` | None (Preferences shows it as sensitive: your IP address, router and traffic) |
| `menuBarHiding` | `menuBarHiding()`, `restartApp()`, and Managr hiding menu bar items for the Menu Bar mod's bar or band (the built-in `menubar` mod only, not a copy) | The menu bar's settings file, allowed in Preferences |

`appleScript()` scripts must name every app they talk to, as `application "Name"` or `application id "bundle id"` (`app` works too; "System Events" is `com.apple.systemevents`), and each must be declared as `automation:<bundle id>`. Managr refuses, before running anything:

- a script that names no app, or names one only at run time (`application someName`, `application ("Mu" & "sic")`);
- an app that isn't declared, or a name no installed app has;
- `do shell script`, `run script`, `load script`, `store script`, `osascript`, `use` (frameworks, scripting additions), `current application`, reading or writing files (`read`, `write`, `open for access`), `open location`, `system attribute`, the clipboard, other machines and `call method`;
- `display dialog … default answer`, `choose file`, `list folder`, `info for`, `mount volume`, `system info`;
- raw event codes (`«…»`), `|piped identifiers|`, `"` inside `(* … *)` comments, whitespace other than ASCII outside strings, and anything else it can't read for sure. Words in strings and comments don't count.

Scripts that hand an app code to run need `runCode` declared too: `do script` (Terminal), `create window … command` (Terminal, iTerm), `do JavaScript` and `execute … javascript` (browsers), `execute`, `run shortcut`. iTerm's `write text` is refused with `write`.

Preferences shows some capabilities as high risk, in the alert color: `runCode`, `automation:*`, and automation for Terminal, iTerm2, System Events, Script Editor and Shortcuts (they can run anything on your Mac) or for a browser (Safari, Chrome, Arc, Edge, Brave, Firefox, Orion, Vivaldi, Opera: it can act in your signed-in web pages).

`automation:*` lets a script talk to any app, with the same refusals. It's for mods whose job is scripting other apps; Preferences shows it as a warning, so declare single apps when you can. Mods' scripts can still do whatever the apps they control allow (Finder can move files, Terminal can run commands): declare only what the mod needs, and say why.

`why` says, in a sentence for someone who isn't technical, what the mod does with it; Preferences › Permissions shows it. A bare string (`"calendar"`) is accepted for built-in mods, but a mod you add needs a `why` for each capability, or it's treated as undeclared.

Built-in mods use Managr's own permissions. A mod you add (or your copy of a built-in) makes these calls through a helper app of its own, named "Managr <title>" in System Settings, so you can allow it apart from Managr.

## 3. `main.js`

`main.js` default-exports a class that extends `View`:

```js
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, props } from "managr";

export default class Hello extends View {
  // Called once, when the mod loads. Set up state here, not in a constructor.
  init(_props, cx) {
    this.count = 0;
  }

  // Called whenever the view needs drawing. Return one element tree.
  // Keep it pure: read state, build elements, change nothing.
  render(cx) {
    const t = theme();
    const p = props();
    return div()
      .id("hello")
      .w(p.width)
      .px(12)
      .py(10)
      .text_size(13)
      .text_color(t.fg)
      .hover((s) => s.bg(t.border))
      .on_click((_e, cx) => {
        this.count += 1;
        cx.notify();
      })
      .child(`Clicked ${this.count} times`);
  }
}
```

### The lifecycle

- **`init(props, cx)`** runs once. Set fields, start timers and kick off the first read here.
- **`render(cx)`** builds the tree. Managr calls it again after `cx.notify()`, after a reload, a theme change, or when the place's size changes.
- **State is plain fields** on `this`. After changing state, call `cx.notify()` to redraw. Never call `cx.notify()` inside `render`: that loops.

### Async work and timers

```js
init(_props, cx) {
  this.data = null;
  this.refresh(cx);
  cx.timer.every(30_000, (cx) => this.refresh(cx));   // poll every 30 s
}

refresh(cx) {
  cx.spawn(async (cx) => {
    try {
      this.data = await appleScript(`tell application "Finder" to get name of front window`);
      this.error = null;
    } catch (e) {
      this.error = String(e.message ?? e);
    }
    cx.notify();
  });
}
```

- **`cx.spawn(async (cx) => …)`** runs async work. Call `cx.notify()` at the end.
- **`cx.timer.every(ms, (cx) => …)`** repeats, and **`cx.timer.after(ms, (cx) => …)`** runs once. Timers stop when the view goes away.
- Poll no more often than the data changes. Once a second is the most a mod should need (Music uses that for its progress bar).

### Events

- **Handlers take `(event, cx)`:** `.on_click((e, cx) => …)`, `.on_mouse_down("left", (e, cx) => …)`.
- **Give every element that handles events a unique `.id("…")`.** Without an id, clicks and hover don't work.
- **In the rail, call `cx.stop_propagation()`** in your click handler if the click shouldn't also count as clicking the app's row, which switches to that app.

## 4. The `managr` module

Import what you use: `import { theme, props, appleScript } from "managr";`

| Call | Returns | Notes |
| --- | --- | --- |
| `theme()` | `{ dark, rail, column, fg, muted, dim, border, tile, alert, quiet, onAlert }` | Colors as hex strings for the current appearance. `fg` for main text, `muted` for secondary text, `dim` for hints and placeholders, `border` for lines, hover fills and tracks, `tile` (a see-through wash) for an icon-shaped background on the rail, `alert` (red) for what needs attention, like today's date, `quiet` (dark grey) for a count that isn't urgent, `onAlert` (white) for text on either. Use these, never hard-coded colors, so light and dark both work. |
| `settings()` | `{ [key]: value }` | This mod's settings: its schema's defaults, then the user's values. See section 2a. |
| `props()` | `{ place, size, width, height, icon?, app?, name?, title? }` | Where this copy of the mod is, and how big. See below. Call it in `render`: it changes as the rail or window resizes. |
| `appleScript(source)` | `Promise<string>` | Runs AppleScript and resolves to its result as text. macOS asks the user once per app before Managr may control it. Rejects if the user refuses. Needs `automation:<bundle id>` for every app it names (section 2b). |
| `events(from, to)` | `Promise<Event[]>` | Calendar events overlapping `[from, to)`, in **seconds** since 1970, all-day ones first. Each has `{ title, start, end, allDay, calendar, color, location }`. macOS asks once for calendar access. Needs the `calendar` capability. |
| `windowImage(id, maxWidth)` | `Promise<{ path, width, height }>` | A picture of a window, at most `maxWidth` pixels wide. Draw it with `image(path)`. Sizes are in pixels: halve them for points on a Retina screen. Needs the `screenRecording` capability. |
| `openPreferences()` | `null` | Opens Managr's Preferences (the Preferences rail item uses it). |
| `tiles()` | `[{ name, title }]` | The mods that open as tiles (`launch`), switched on. |
| `openTile(name)` | `null` | Opens a mod (by folder name) as a tile in the current space. |
| `quit()` | `null` | Quits Managr. |
| `signals()` | `[{ source, id, kind, title, detail?, urgency?, app?, created, updated, actions? }]` | The live signals sent to Managr's bus (things that want you), most urgent first, without the ones you dismissed. `app` is the bundle id a signal belongs to; without one it belongs to no app on the rail. |
| `openSignal(source, id)` | `null` | Runs the signal's first action: opens its URL, brings its app forward, focuses its herdr pane or runs its command. |
| `dismissSignal(source, id)` | `null` | Hides the signal until its sender sends it again with a newer `updated`. |
| `closeWindow()` | `null` | In a tile: closes the tile's window. |
| `moveWindow()` | `null` | In a tile: starts dragging the window. Call it from `on_mouse_down`. |
| `setSetting(key, value, block?)` | `null` | Saves one of this mod's settings in `settings.json` (`null` clears it), keeping the user's comments. Another mod's block only if `writes` lists it. Throws if the save fails. |

## 4a. More of the `managr` module

The built-in mods (the rail, apps, spaces, popovers, menus) are written with the same module. These calls are for mods that draw surfaces of their own or work with apps, windows and spaces. Points are measured from the main screen's top left.

| Call | Returns | Notes |
| --- | --- | --- |
| `screens()` | `[{ frame, visible, main }]` | Each screen, the main one first: the whole screen and the part the menu bar and Dock leave. Rects are `{ x, y, width, height }`. |
| `pointer()` | `{ x, y, buttons, synthetic }` | Where the pointer is on screen, and the buttons held anywhere (bit 1 left, bit 2 right). A pop-up closes itself on a press outside it. `synthetic` is `true` while Managr clicks a menu bar item for a mod (`pressItem()`): a surface over the menu bar lets clicks through meanwhile, or the click lands on it. |
| `openSurface(mod, { frame?, props?, key?, fit? })` | `number` | Opens a mod as a pop-up surface over other windows, at `frame`. `props` reach its `props()`, with `surface` (its id). A `key` replaces the surface open under it. `fit` sizes the window to what the mod draws: `"start"` (or `true`) keeps its top, `"end"` its bottom, `"center"` its middle. Returns its id. |
| `openSurfaceKey(key)` | `string \| null` | The mod open as a surface under `key`, or `null`. |
| `closeSurface(id)` | `null` | Closes a surface. One already closed is fine. |
| `setFrame(rect)` | `null` | In a surface: moves and sizes its window. |
| `setVisible(visible)` | `null` | In a surface: shows or hides its window. Hidden, it keeps running. |
| `ignoreMouse(through)` | `null` | In a surface: while `true`, clicks pass through its window to what's under it. |
| `overMenuBar(over)` | `null` | In a surface: `true` puts its window over the menu bar and its items (still under menus, so an item's own menu opens over it); `false` puts it back. |
| `menuBar()` | `{ frame, shown } \| null` | The main screen's menu bar as the window server has it: its frame, and whether it shows (it doesn't in a full-screen app's space, or while it hides itself until it slides down). `null` when none is listed. |
| `log(text)` | `null` | A line in Managr's log under your mod's name: one line, at most 300 characters, and at most 10 lines a minute (the rest are dropped). Say what's worth knowing once, not on every poll. |
| `surface(mod)` | `{ radius, edge, shadow, … } \| null` | A mod's box: its `mod.json` `surface` with the user's overrides, or `null` when it declares none. |
| `modTitle(name)` | `string` | A mod's title, or its name. |
| `shared(key)` | any | A value any mod can read (`null` if unset), kept in memory while Managr runs. |
| `share(key, value)` | `null` | Sets a shared value; `null` clears it. |
| `route(bundle, place)` | `string \| null` | Which mod the routes give an app in `"rail"` or `"popover"`, or `null` for none. For a menu bar item, `place` is `"menuBarIcon"` or `"menuBarCard"` and `bundle` a list of its names (key, id, bundle id): the Menu Bar mod's routes (section 8). |
| `battery()` | `{ percent, charging, plugged } \| null` | The battery's charge (0 to 100), whether it's charging and whether the Mac is plugged in. `null` on a Mac without a battery. |
| `wifiName()` | `Promise<string \| null>` | The Wi-Fi network's name. `null` when Location isn't allowed, Wi-Fi isn't connected, or macOS won't say. The first call makes macOS ask for Location (Managr's for a built-in mod, your mod's helper's for yours); that call answers `null`, and later ones the name once allowed. Needs the `location` capability. |
| `wifiInfo()` | `Promise<{ ssid, rssi, noise, channel, band, width, txRate, security, interface, ip, router } \| null>` | The Wi-Fi link, or `null` when Wi-Fi is off or not joined. `rssi` and `noise` in dBm, `band` `"2.4"`, `"5"` or `"6"` (GHz), `width` the channel's width in MHz, `txRate` the link speed in Mbps, `security` in words ("WPA2 Personal"), `ip` the interface's IPv4 address and `router` its default route's router (both `null` when there's none). `ssid` is the network's name only for a built-in mod that also declares `location`, once Location is allowed; it never asks (use `wifiName()` for that), and is `null` otherwise. IPv4 only: on a network without an IPv4 default route, `router` is `null`. There's no public IP address: finding it means asking a server outside your Mac. Needs the `network` capability. |
| `networkRates()` | `{ interface, up, down } \| null` | Bytes a second sent (`up`) and received (`down`) on the primary interface (the default route's), from its counters, since the last call by any mod; `up` and `down` are `null` on the first call and right after the interface changes. Calls under half a second apart get the last answer again. `null` without a network (or without an IPv4 default route). Call it from a timer, not while drawing. Needs the `network` capability. |
| `describeItems(items)` | `[{ name?, state?, icon? } \| null]` | What describer mods (section 12) say about menu bar items, one answer per item in order: `items` are `{ id, bundle, app, ident, title }` from `menuBarItems()`. The Menu Bar mod uses it; any mod may. |
| `openAccessibilitySettings()` | `null` | Opens System Settings at Privacy & Security › Accessibility, for a mod whose helper needs it. |
| `hasIcon(name)` | `boolean` | Whether Managr ships that Lucide icon. |
| `apps()` | `[{ name, bundle, icon, active, hidden, helper }]` | Running apps that show in the Dock, in launch order. `icon` is a path for `image()`; `helper` marks macOS helpers most surfaces leave out. |
| `appIcon(bundle, size?)` | `string \| null` | An app's icon, running or not, as a path for `image()`, rendered for `size` points (40 unless given). |
| `appName(bundle)` | `string` | An app's name, or its bundle id if it isn't installed. |
| `activateApp(bundle)` | `null` | Brings an app forward, opening it if needed. |
| `hideApp(bundle)`, `quitApp(bundle)`, `revealApp(bundle)` | `null` | Hides an app, quits it, or shows it in the Finder. |
| `frontWindow(pid)` | `number \| null` | The window server id of an app's front window, or `null` when it has none on screen. |
| `appOrder()` | `string[]` | The order apps were dragged into, as bundle ids. Apps not in it go after. |
| `setAppOrder(order)` | `null` | Saves that order. |
| `lastSpaces()` | `{ [bundle]: index }` | The space each app was last used in. |
| `dockBadges()` | `Promise<[{ name, badge }]>` | The badges the Dock shows, by the Dock item's title. |
| `tabs(bundle)` | `Promise<[{ window, index, title, url, active }] \| null>` | A browser's tabs, through Apple Events. `null` for an app that isn't a browser Managr knows. |
| `focusTab(bundle, tab)` | `null` | Brings a tab from `tabs()` and its window to the front. |
| `menuBarItems()` | `Promise<[{ id, app, bundle, title, frame }]>` | The items in the main screen's menu bar, left to right; macOS 27 and later (`[]` before). `id` stays the same while the item does. Needs the `menuBar` capability, and Accessibility (Managr's for a built-in mod, your mod's helper's for yours; System & App Protection Override on macOS 27.3); until then it fails saying so. |
| `menuBarDrawn()` | `Promise<{ x, width } \| null>` | How far everything drawn in the main screen's menu bar's items reaches, from the leftmost's left edge to the rightmost's right end: every item drawn there, those `menuBarItems()` doesn't list among them (Managr's own, items without a menu such as the System & App Protection Override indicator). `null` when nothing is, or before macOS 27. Needs the `menuBar` capability. The Menu Bar mod's bar covers it. |
| `menuBarHiding()` | `{ hidden, restart, error }` | What Managr hides in the menu bar for the Menu Bar mod's bar or band (`hide_in_menu_bar`): `hidden` holds the bundle ids and Apple's item ids it switched off; `error` says why it can't (the menu bar's settings file isn't allowed yet in Preferences › Permissions). Items hidden this way come from `menuBarItems()` with `hidden: true` and no frame while their app still offers them. `restart` lists `{ bundle, name }` for apps Managr switched off whose item is still drawn after two passes: they hide it only after they restart. |
| `restartApp(bundle)` | `Promise<boolean>` | Quits an app on `menuBarHiding()`'s `restart` list politely and opens it again once it has quit (up to 10 s). If it didn't quit (it asked to save, say), it's left alone and the promise fails saying so. Other apps are refused. Needs the `menuBarHiding` capability. |
| `pressItem(id)` | `Promise<boolean>` | Opens an item as a click would. |
| `itemMenu(id)` | `Promise<[{ title, enabled, checked, index, children? }] \| null>` | An item's menu, read without it showing; `null` when it opens a popover or window. A separator has an empty title. |
| `appMenus()` | `Promise<{ x, y, width, height, bundle } \| null>` | The front app's menus in the main screen's menu bar (Apple, its name, File, Edit…): the frame around them and the app's bundle id; `null` when it has none there. The Menu Bar mod's bar never covers them. |
| `runMenuEntry(id, path)` | `Promise<boolean>` | Runs an entry by its `index`es, down through submenus (`[2, 0]`), without the menu showing. |
| `spaces()` | `[{ index, name, is_active, window_count, windows }] \| null` | The window engine's spaces and their windows, in order. `null` while it isn't answering. |
| `windowEngineStatus()` | `string \| null` | Why the window engine isn't answering, while it isn't. |
| `managed()` | `boolean` | Whether the window engine is managing windows now (⌥Z toggles it). |
| `setManaged(on)` | `null` | Turns managing windows on or off. |
| `switchSpace(index)` | `null` | Shows a space. |
| `moveWindowToSpace(windowServerId, index)` | `null` | Moves a window to a space, staying where you are. |
| `focusWindow(window)` | `null` | Brings a window from `spaces()` forward. |
| `setGaps(left, right, bottom)` | `null` | How far the window engine keeps windows from the screen's edges, in points (room for a rail). Applies at once. |
| `tileOf(windowTitle)` | `{ name, title, icon } \| null` | The mod a tile window shows, by the window's title. |
| `closeTile(pid)` | `null` | Closes a tile by its process id. |
| `agents()` | `[{ terminal, name, detail, folder, activity, is_agent, place }]` | herdr's agents and terminals. `activity` is `blocked`, `error`, `working`, `done` or `idle`. |
| `asksWaiting()` | `boolean` | Whether herdr's Asks panel is installed and has something waiting. |
| `focusPane(terminal)` | `null` | Shows a herdr terminal and brings Herdr forward. |

Preferences (the `managr-preferences` mod) also gets calls for editing other mods' settings, switching mods on and off, copying them, and permissions. They exist only for that mod; any other mod that imports them fails to load.

### `props()` in each place

| `place` | `size` | `width` × `height` | Extra fields |
| --- | --- | --- | --- |
| `rail` | `"icon"` | The icon's box, 40 × 40 at the standard icon size (the user can make it 32 to 64; the wide rail shows the app's name beside it, not the mod) | `icon` (the app icon's shape, below); `app` (bundle id), `name` (app name), none for rail items |
| `popover` | `"card"` | 276 × 0. **0 height means: take the height your content needs.** | `app`, `name` when it's about an app; `window` (`{ id, title, … }`) when it's about one of its windows |
| `surface` | `"card"` | The window's size, as the mod sets it (`setFrame`) | `surface` (its id) and whatever its opener passed: `bar: true` for the Menu Bar mod's bar, which Managr opens |
| `tile` | `"card"` (or `"titlebar"` for the title bar mod) | While the tile first opens: 468 × 0, and the window fits your content. After that: the window's real size. | `title` (the tile's title) |

### Drawing as an app icon

In the rail, a mod stands in for an app's icon, so it should look like one. `props().icon` gives the shape macOS draws app icons in, for the current icon size:

| Field | At the standard 40-point box | |
| --- | --- | --- |
| `size` | 32 | The icon's side. |
| `radius` | 7 | Its corner radius. |
| `inset` | 4 | From the box's edges to the icon. |

Managr draws nothing behind your mod and clips it only to the box, not the shape. Its look is yours: draw a `size` × `size` element with `.rounded(radius)`, centered in the box, and give it a background that works in light and dark (`theme().tile`, a see-through wash that shows on the rail in both, or your own colors chosen with `theme().dark`). Round images with the same radius. Scale text and glyphs with `size` too (`k = icon.size / 32`).

```js
rail(p, t) {
  const { size, radius } = p.icon;
  const k = size / 32;
  return div().w(p.width).h(p.height).flex().items_center().justify_center()
    .child(div().size(size).rounded(radius).bg(t.tile).flex().items_center().justify_center()
      .child(svg("icons/timer.svg").size(Math.round(15 * k)).text_color(t.fg)));
}
```

The corners are plain arcs: close to, but not quite, the continuous curve of Apple's icons.

One mod can serve every place. Branch on `props().place`:

```js
render(cx) {
  const p = props();
  if (p.place === "rail") return this.rail(p);
  if (p.place === "tile") return this.big(p);
  return this.card(p);   // popover
}
```

## 5. Building elements

From `gpui-kit`: `div()`, `svg(path)`, `image(path)`. From `gpui-base`: `h_flex()` (a row) and `v_flex()` (a column), which are `div()` with flex already set.

Numbers are points. Common methods:

- **Layout:** `.flex()`, `.flex_col()`, `.flex_1()`, `.flex_none()`, `.items_center()`, `.justify_center()`, `.justify_between()`, `.gap(n)`, `.w(n)`, `.h(n)`, `.size(n)`, `.w_full()`, `.h_full()`, `.min_w(0)`, `.p(n)`, `.px(n)`, `.py(n)`, `.pt(n)`, `.pb(n)`, `.pl(n)`, `.pr(n)`, `.m…` likewise, `.absolute()`, `.relative()`, `.top(n)`, `.left(n)`, `.overflow_hidden()`.
- **Look:** `.bg(color)`, `.text_color(color)`, `.text_size(n)`, `.font_weight(600)`, `.line_height(1.2)`, `.rounded(n)`, `.border(1)`, `.border_b(1)`, `.border_color(color)`, `.opacity(0.5)`, `.truncate()`.
- **Interaction:** `.id("…")`, `.hover((s) => s.bg(…))`, `.on_click((e, cx) => …)`, `.on_mouse_down("left", (e, cx) => …)`.
- **Content:** `.child(elementOrString)`, `.children([…])`.
- **Conditionals:** `.when(condition, (el) => el.child(…))` keeps one chain instead of branching.
- **Widths in percent:** `.w("40%")` works, handy for progress bars.

Icons: `svg("icons/<lucide-name>.svg").size(16).text_color(t.fg)`. Managr ships the whole Lucide set. The SVG is tinted by `text_color`.

The full API, every method with its documentation, is in `gpui-kit.d.ts`. The runtime writes a copy into your mod's folder the first time it loads the mod, with a `jsconfig.json`, so an editor can check your code. Don't edit `gpui-kit.d.ts`.

## 6. Design rules

Mods should look like part of Managr:

- **Colors only from `theme()`.** The rail and popovers already have a background, so a mod has none of its own unless it needs one (a progress track, a hovered button).
- **Text:** 13 for primary text in popovers, 12 for secondary, 11 and 10 in the rail. `font_weight(600)` for titles only. The system font is San Francisco; don't set a font.
- **The rail is small.** At 40 × 40, show one glyph or one button, centered.
- **Popovers:** padding `px(12)`, `py(10)`. Never wider than `props().width`. Let height follow your content.
- **Tiles:** pad your content (24 works) and give it a natural size when first drawn, because the window fits itself to that. After the tile settles, fill `props().width` and `props().height`.
- **Hover:** clickable things get `.hover((s) => s.bg(t.border))` and rounded corners.
- **Empty and error states** are a short sentence in `t.dim`, in plain words that say what to do: "Allow Managr to control Music when asked." Never show a raw exception as the only content if you can explain it.
- **Words:** sentence case everywhere ("Nothing playing", not "Nothing Playing"). No exclamation marks, no emoji.

## 6a. Your box, and only your box

Every mod owns its box: how it looks, and everything inside it. Nothing outside reaches in, and a mod never reaches out. A mod that hosts others (the rail, a popover, a tile) gives each child a slot, the way a page hosts an iframe.

Declare your box's look in `mod.json`:

```json
"surface": { "radius": 10, "edge": true, "shadow": false }
```

| Field | Default | Meaning |
| --- | --- | --- |
| `radius` | `12` | Corner radius in points. |
| `edge` | `true` | A thin border. |
| `shadow` | `true` | A soft shadow. |

No glass and no blur: mods' boxes are solid, in `theme()` colors.

Without `surface`, your mod has no box of its own and draws straight onto its host's surface. That's right for most mods.

The rail and popovers are mods too: `rail` and `popover` in the mods folder, with `"host": true` (places other mods go; always on). The rail reads its own surface with `surface("rail")` and draws it. To change how the rail looks, override its `surface` in `settings.json`. In a popover's card, a mod whose `surface` asks for a box gets one: the popover frames it with that radius, edge and shadow.

The window preview (`window`, popovers' default content) has `"fixed": true`: part of Managr, always on. Its `preview` setting (`"window": { "preview": false }`) turns the picture off, leaving the window list. The window manager is a mod too, `windows`: a service with `"service": true` that draws nothing. Its settings are your spaces (`spaces`) and the apps pinned to every space (`pinned`). Mods read them with `settings("windows")`; a mod that lists `"windows"` in `writes` may change them. The window engine's live state comes from `spaces()` and the calls in section 4a.

### Coming: talking to your host

These aren't built yet. They're listed so mods written today fit them:

- **`emit(name, payload)`:** a child asks its host for something (open, close, more room); the host decides.
- **`store`:** shared state by key (the current space, the agent list), read and subscribed to, instead of every mod polling for it. Until then, `shared()` and `share()` (section 4a) hold values by key that any mod can read, without subscriptions.
- **`slot(name)`:** a host mod placing children, the way routes place mods in the rail and popovers.

Until then, keep a mod self-contained: everything it shows comes from its own state, `props()`, `theme()` and the `managr` calls.

## 7. Rules that bite

- **`line_height` is a multiplier.** `.line_height(1.1)`, not `.line_height(14)`; 14 means fourteen times the font size.
- **No browser APIs.** There's no `document`, no `fetch` you can count on, and no DOM events. `localStorage` exists and survives restarts (values are strings: `JSON.stringify` objects). For anything on the Mac, use `appleScript()` or the `managr` calls.
- **Times from `events()` are in seconds,** while JavaScript `Date` uses milliseconds: `new Date(e.start * 1000)`.
- **Don't do work in `render`.** No `appleScript`, no `spawn`, no timers there. One exception: kicking off a fetch when something it depends on changed, guarded so it happens once (see how the Window mod takes a new picture only when `props().window` changes).
- **AppleScript launches apps** if you `tell` one that isn't running. Check first: `if application "Music" is not running then return "stopped"`.
- **Clicks without an `.id()` do nothing.**
- **A thrown error in `render`** shows the error in place of your mod. Wrap anything uncertain and keep the last good state.

## 8. Putting a mod somewhere: routes

Routes decide which mod an app gets in each place. They're settings of the place's host mod: `routes` in the `rail` block (in place of an app's icon) and in the `popover` block (what hovering an app shows). Each is a list read top to bottom; the **first** route that matches the app wins. Keep the catch-all `"*"` last.

```json
{
  "rail": {
    "routes": [
      { "match": ["com.apple.Music"], "mod": "music" },
      { "match": ["com.apple.iCal"], "mod": "calendar" }
    ]
  },
  "popover": {
    "routes": [
      { "match": ["com.apple.Music"], "mod": "music" },
      { "match": ["com.apple.Safari", "com.google.Chrome*"], "mod": "none" },
      { "match": ["*"], "mod": "window" }
    ]
  }
}
```

- **`match`:** one bundle id or a list of them (`com.apple.Music`), ignoring case. `*` matches any run of characters (`com.google.Chrome*`, or `*` for every app). Apps are always named by bundle id in settings, never by name: names are ambiguous and change with the language. Preferences lists the apps behind the ids under the editor.
- **`mod`:** a mod's name, or `"none"` for the place's default: the app's own icon in the rail, the list of its windows and tabs in a popover.
- Your `routes` replace the defaults (in the host's `mod.json`) as a whole, so copy the defaults you want to keep.
- A mod switched off (`"enabled": false` in its block, or its switch in Preferences) is skipped; the app falls through to the next route.

### Menu bar items

The Menu Bar mod shows the menu bar items you keep (`keep`) and More (⋯) for the rest, where its `place` setting says: `"bar"` (the default), a bar of its own on the main screen's menu bar, over the items macOS draws there: a rounded rectangle centred in the menu bar's height, ⋯ at its left end, reaching from the leftmost of them to just past the right end of the rightmost (the clock), so it covers them all (the corner right of the clock, where macOS shows its privacy indicator, stays clear), at least as wide as its icons (it grows left as you keep more), never over the front app's menus (it stops short of them, and says so in Managr's log), and it hides while the menu bar does (a full-screen app's space, or a menu bar that hides itself); or `"rail"`, a band in the rail, while `menubar` is in the rail's `items`. The bar is a surface of its own, apart from the rail: it shows while the rail is hidden, and with `place` `"bar"` the rail leaves `menubar` out of its items (your list stays as it is). Hovering an icon in the bar shows its name below it; a click opens its card below the bar (or presses the item under the bar, which opens its own menu right under it), a right-click the card for keeping or moving it, and ⋯ the card with the rest.

Its `routes` (in the `menubar` block) give a menu bar item a mod of its own: `icon` draws the item in the band or the bar, `card` takes its card. Each route's `match` names items by key (`bundle|identifier`, as the card writes them), full id or bundle id, with `*` as above. As for apps, the first route that matches and names that kind (`icon` or `card`) wins, `"none"` keeps the band's own, and a switched-off mod falls through.

```json
{
  "menubar": {
    "routes": [
      { "match": ["com.apple.menuextra.wifi"], "icon": "wifi", "card": "wifi" }
    ]
  }
}
```

- **`icon`:** drawn in the item's cell in the band or the bar, and as the wide rail's icon in its row (with 44 points more beside it there). `props()` is `{ place: "menubar", item, size, width, height, side, wide }`: `item` is `{ id, bundle, app, ident, title }`, `size` the band's icon size, `width` × `height` the cell, `side` the rail's edge (`"top"` in the bar). The band still draws the row's name and state (describers apply), handles hover and clicks, and lights the cell.
- **`card`:** shown in place of the item's card, with `props()` `{ place: "popover", size: "card", width: 276, height: 0, item }`. Under it the Menu Bar mod adds "Open <name> menu…", which shows the item's own menu (or presses the item when it has none). A right-click on the item still shows the card for keeping or moving it.
- A routed mod learns its item's title (and app and bundle id) without declaring `menuBar`: routes are yours to set, so route items only to mods you trust with what their titles say.
- An embedded mod may stay loaded while hidden (it's unloaded when its window closes): read only while drawn (the built-in `wifi` mod notes when it last drew, and stops reading when a redraw it asked for doesn't come).

That's the default: the built-in `wifi` mod for Wi-Fi.

### Rail items

Some mods don't belong to an app: Trash, Preferences. They go at the rail's end, after the spaces, listed in the rail's `items` setting:

```json
{ "rail": { "items": ["trash", "preferences"] } }
```

That's the default. An item is drawn in the rail like a mod in place of an app's icon (`props()` has `place: "rail"`, no `app`) and may handle its own clicks (call `cx.stop_propagation()`); otherwise a click opens its card at once. Hovering it shows its card (`place: "popover"`), or just its title when its `mod.json` says `"card": false`. Items never scroll.

An item can draw a **band**, several small icons in a row along the rail, as Menu Bar does with the menu bar items you keep. It calls `share("band:<its name>", true)`, draws its icons at `props().width` each (one icon's size), sized outright, and handles their hover and clicks itself (opening its own card with `openSurface("popover", …)`). The rail then doesn't light it or open its card. `props().small` is the rail's small-icon layout (`"row"`, `"wrap"` or `"storeys"`): in `"wrap"`, a band folds itself into two lines across the rail.

Tiles don't need a route: a mod with `"launch": true` is opened from Managr's menu bar item (Open Desk).

## 9. Testing

Keep logic that doesn't draw (parsing AppleScript output, formatting times) in a sibling file such as `logic.js`, with plain exports and no imports from `gpui-kit` or `managr`. Then Node can test it:

```js
// logic.js
export function shortClock(date) { /* … */ }
```

```js
// main.js
import { shortClock } from "./logic.js";
```

In Managr's repo, tests live in `test/<mod>-widget.test.js` and run with `npm test`.

To try a mod: save it into your mods folder, then route an app to it (`routes` in the `rail` or `popover` block, in Preferences › Mods), or set `"launch": true` and open it as a tile. Managr's log is at `/tmp/managr.log` when it's started with `open --stdout /tmp/managr.log --stderr /tmp/managr.log /Applications/Managr.app`; load errors appear there and in place of the mod.

## 10. A complete example

A countdown mod. In the rail, a ring shows the time left; in a popover, Start, Pause and Reset; as a tile, a large clock.

`pomodoro/mod.json`:

```json
{
  "spec": "0.5",
  "title": "Pomodoro",
  "icon": "timer",
  "launch": true,
  "settings": {
    "minutes": { "type": "number", "default": 25, "unit": "min", "min": 1, "title": "Length of one run" }
  }
}
```

`pomodoro/clock.js`:

```js
// Seconds as m:ss.
export function clock(seconds) {
  const s = Math.max(0, Math.round(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
```

`pomodoro/main.js`:

```js
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, props, settings } from "managr";
import { clock } from "./clock.js";

// The run's length from settings, checked: the file is hand-edited.
function length() {
  const m = Number(settings().minutes);
  return (Number.isFinite(m) && m >= 1 ? m : 25) * 60;
}

export default class Pomodoro extends View {
  init(_props, cx) {
    // Survives restarts: when the current run ends, or null.
    this.endsAt = Number(localStorage.getItem("endsAt")) || null;
    this.left = length();
    cx.timer.every(1000, (cx) => {
      if (!this.endsAt) return;
      this.left = Math.max(0, (this.endsAt - Date.now()) / 1000);
      if (this.left === 0) this.stop();
      cx.notify();
    });
  }

  start() {
    this.endsAt = Date.now() + this.left * 1000;
    localStorage.setItem("endsAt", String(this.endsAt));
  }

  stop() {
    this.endsAt = null;
    localStorage.removeItem("endsAt");
  }

  button(id, label, t, action) {
    return div()
      .id(id)
      .px(10)
      .py(4)
      .rounded(6)
      .text_size(12)
      .text_color(t.fg)
      .hover((s) => s.bg(t.border))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        action();
        cx.notify();
      })
      .child(label);
  }

  render() {
    const t = theme();
    const p = props();
    const running = Boolean(this.endsAt);
    if (p.place === "rail") {
      return h_flex()
        .w(p.width)
        .h(p.height)
        .justify_center()
        .items_center()
        .child(svg("icons/timer.svg").size(16).text_color(running ? t.fg : t.muted));
    }
    const big = p.place === "tile";
    return v_flex()
      .when(big, (el) => el.p(24))
      .when(!big, (el) => el.px(12).py(10))
      .gap(8)
      .items_center()
      .child(div().text_size(big ? 40 : 22).font_weight(600).text_color(t.fg).child(clock(this.left)))
      .child(
        h_flex()
          .gap(4)
          .child(running ? this.button("pause", "Pause", t, () => this.stop()) : this.button("start", "Start", t, () => this.start()))
          .child(this.button("reset", "Reset", t, () => { this.stop(); this.left = length(); })),
      );
  }
}
```

To use it: copy the folder into `~/Library/Application Support/Managr/mods/pomodoro/`, then add a route to it in the `rail` or `popover` block (Preferences › Mods), or open it from Managr's menu bar item.

## 11. Checklist before you're done

- `mod.json` has `spec` (`"0.5"`), `title` and `icon`; the folder name is lowercase with dashes.
- `main.js` default-exports a class extending `View`, with state set in `init`.
- Every color comes from `theme()`; every size fits `props()`.
- Anything a user might want different is a setting with a default, read through `settings()`.
- Every clickable element has a unique `.id()` and a hover state.
- Async work runs in `cx.spawn` and ends with `cx.notify()`; nothing async in `render`.
- The rail version draws in `props().icon`'s shape on a background that works in light and dark, and click handlers there stop propagation.
- Empty and error states say what to do, in sentence case.
- Pure logic sits in its own file, with a Node test if it's in Managr's repo.

## 12. Describer mods

A describer turns an app's menu bar item into a better short line for the Menu Bar band and its card. OneDrive's item is titled "OneDrive\nBacked up and synced"; the built-in `onedrive-status` mod makes that "OneDrive", "Synced". A describer is two files and no view:

```
onedrive-status/
  mod.json      { "spec": "0.5", "title": "OneDrive status", "icon": "cloud",
                  "describes": ["com.microsoft.OneDrive-mac"] }
  describe.js   export function describe(item) { … }
```

```js
// describe.js
export function describe(item) {
  const status = String(item.title).split("\n").slice(1).join(" ").toLowerCase();
  if (/paused/.test(status)) return { name: "OneDrive", state: "Paused", icon: "pause" };
  if (/backed up|up to date/.test(status)) return { name: "OneDrive", state: "Synced" };
  return null;
}
```

- `item` is `{ id, bundle, app, ident, title }`: the item's id, its app's bundle id and name, the item's identifier within the app, and its title as the menu bar has it (lines split by `\n`).
- `describe(item)` answers `{ name?, state?, icon? }`, or `null` to leave the item as it is. `name` replaces the item's name; `state` its state (`""` shows none; leave it out to keep the title's); `icon` is a Lucide icon Managr ships, drawn in place of the app's icon. Text is cut at 60 characters; an icon Managr doesn't ship is dropped.
- `describe.js` is plain JavaScript, one file of 256 KB at most: no imports. Importing `managr` is refused, and nothing else resolves. It runs alone in a QuickJS runtime of its own (8 MB of memory), with no access to files, apps or the network, so it needs no capabilities.
- It must answer fast: a call longer than 20 ms (promises it leaves count) is stopped, and the describer is off until you save it again, even if it answered in the end. One that throws only loses that answer. Both are logged, once. One stuck in a built-in that can't be stopped stays off until Managr restarts.
- `describes` names bundle ids. `*` matches any run of characters, but only after your own vendor's prefix (`com.example.*`): a bare `*`, `com.*`, `*.OneDrive` and any glob over `com.apple.` are refused and logged.
- The first describer (by mod name) whose `describes` names the item's bundle id answers. Yours override a built-in by name, like any mod (Preferences › Mods › Edit a Copy), and a describer switched off in Preferences isn't asked.
- Describers reload when `describe.js` or `mod.json` changes. Keep `describe` pure, and test it in Node.

## Changes

| Version | Changes |
| --- | --- |
| 0.5 | `capabilities` in `mod.json`, each with a `why` (section 2b). Breaks mods that call `appleScript()`, `tabs()`, `focusTab()`, `events()`, `windowImage()` or the menu bar calls without declaring them; a mod you add also needs a `why` for each. `openFullDiskAccessSettings()` is gone. Built-in mods use Managr's permissions; mods you add keep their helper apps. Later in 0.5, adds only: `wifiName()` and the `location` capability, which Preferences shows as sensitive; describer mods (`describes` and `describe.js`, section 12) and `describeItems()`; menu bar item routes (`routes` in the `menubar` block, `icon` and `card`; `route()` takes `"menuBarIcon"` and `"menuBarCard"` and a list of names), `wifiInfo()`, `networkRates()` and the `network` capability; the Menu Bar mod's bar (its `place` setting), where a routed icon's `side` is `"top"`; `overMenuBar()`, `menuBar()`, `appMenus()`, `menuBarDrawn()`, `log()` and `pointer().synthetic`. |
| 0.4 | `props().icon`, the app icon's shape in the rail, and `theme().tile`. Rail mods draw their own icon background, and rail items get the same `props()` as other rail mods. Section 4a lists the calls built-in mods use; `setSetting()` and `writes`. The `"sidestep"` module name is gone: import `managr`. Breaks two things: the old `"sidestep"` module is gone (import `"managr"`), and a rail item's `props().icon` is the icon object, as for any rail mod, not a number. Otherwise adds only. |
| 0.3 | The signal bus: `signals()`, `openSignal()` and `dismissSignal()`. The host module is `managr` (the app was Sidestep; 0.4 dropped the old `"sidestep"` name). Adds only; 0.2 mods work unchanged. |
| 0.2 | `settings` in `mod.json`, `settings()`, and the user's `~/.config/managr/settings.json` (with `surface` overrides and `enabled`). Routes moved into the `rail` and `popover` settings. The `chrome` mod is now `titlebar`. Routes match bundle ids only (no longer app names). Rail items (`rail.items`), `card`, `openPreferences()`, `tiles()`, `openTile()` and `quit()`. `theme().alert`. The rail's 96-point middle width is gone, so rail mods always get `size: "icon"`. Adds only for mods; 0.1 mods work unchanged. |
| 0.1 | First version: `mod.json` (`spec`, `title`, `icon`, `launch`, `stack`, `surface`), the `View` lifecycle, the `managr` module, places and `props()`, routes. |
