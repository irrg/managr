# Writing a Managr mod

**Mod spec 0.6**

This is everything needed to write a Managr mod from scratch, without reading Managr's code. It is written to be handed to a person or a language model as the whole brief.

Managr does signal management for macOS: it reads what's going on in your apps and what wants you. Everything it shows is drawn by mods. A **mod** is a small piece of UI written in JavaScript: a folder with a `mod.json` and a `main.js` (section 1).

Mods run in herdr's mod runtime: QuickJS driving GPUI, Zed's native UI framework. There is no DOM, no HTML and no CSS. You build an element tree with chained method calls, in the style of Tailwind class names.

## Mods and hosts

**A mod draws something, and a host decides where it appears.** Managr gives every mod two homes:

- **A window of its own:** a tile, among your other windows (`"launch": true`: an app of its own in `~/Applications/Managr`, opened from Spotlight, Finder, the rail, `managr://open/<name>`, Managr's menu bar item, or by another mod with `openTile()`), or a pop-up surface over them, opened by Managr (the rail is one) or by another mod (`openSurface()`, section 4a).
- **Embedded by another mod,** its host: the host draws it with `Mod()` and gives it a `place`, a size and props (section 8b).

A host is a mod too. The rail, the thin bar at the screen's edge that Managr ships with, is a mod that holds mods: its sections, the apps' icons in them (or the mods routed in their place), items such as Trash, and the cards they open. It's a case study, not the centre: section 8 walks through it and the other hosts Managr ships, and any mod can be a host.

A mod learns where it is from `props()` (`place`, size, and what its host passes; section 8), and one mod can serve every place by branching on `props().place`.

### Kinds of mod

Kinds go by role, not by location: the same view can be an app's icon in the rail, a card and a tile.

| Kind | What it does | How `mod.json` marks it | Examples |
| --- | --- | --- | --- |
| **view** | Draws. Any host can place it. | The default: a `main.js` exporting a `View` (section 3). `launch` lets it open as a tile, `tile` sets that window's size, `length` sizes it as a rail section, `card: false` shows a rail item's title on hover instead of its card (section 2). | `calendar`, `music`, `trash`, `wifi`, `pomodoro` (section 10) |
| **host** | Embeds views and decides their places, sizes and props, possibly through routes. | A view whose `main.js` draws other mods with `Mod()` (section 8b); routes, if it has them, are a `routes` setting. Managr's own hosts also say `"host": true`: always on, listed in Preferences as "A place mods go". Preferences › Mods groups mods by the host that holds them, under "In the" and the host's `title` ("In the rail"): what it has embedded while Managr runs, plus what its settings place in it (its `routes`; the rail's sections). | `rail`, `popover` (section 8) |
| **service** | No view: facts, settings or a provider other mods ask. | `"service": true` (Managr's own; no `main.js`, always on), or `"provides": "spaces"` for a spaces provider (section 6a), which may draw as well. | `windows` (its `pinned` setting); a spaces provider you add |
| **stack** | Views shown together, top to bottom in one tile. | `"stack": [names]`; needs no `main.js`; usually with `launch`. | none built in; `["titlebar", "music"]` makes one |

### Which do I make?

| The person wants | Make | Where it goes, and how it gets placed |
| --- | --- | --- |
| Something to glance at, in the rail | a view | As a rail section: `{ "mod": "<name>" }` in the rail's `sections`, with a `length` in `mod.json` if it has a fixed size (section 8a). Or as a small item, with a card on hover: its name in an `{ "items": [...] }` section (section 8). |
| A panel of details opened from the rail | a view | A rail item: its name in an `{ "items": [...] }` section. The same mod draws its icon in the rail (`place: "rail"`) and its card (`place: "popover"`) on hover or click (section 8). |
| To replace how an app shows | a view | Routed by the app's bundle id (section 8): `routes` in the `rail` block puts it in place of the app's icon (`place: "rail"`), `routes` in the `popover` block makes it the card hovering the app shows (`place: "popover"`). |
| A window they open | a view with `"launch": true` | A tile, and an app of its own that Spotlight finds and the rail can keep (section 8). |
| Several views together | a stack | `"stack"` lists them; with `"launch": true` it opens as one tile. |
| A surface that holds other mods | a host | Its `main.js` places them with `Mod()` (section 8b); the host itself goes anywhere a view goes. |
| Spaces, from a window manager | a service | `"provides": "spaces"` (section 6a); placed as a rail section to show them. |

If it isn't clear what the mod shows or where it should appear, ask before writing it.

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
  main.js       required: the view (not for a stack)
  logic.js      optional: pure functions, testable in Node
```

The folder's name is the mod's name: lowercase, with dashes, such as `pomodoro` or `next-meeting`. Routes and stacks refer to it by that name. Two mods whose names differ only in case or in characters other than letters, digits and dashes (`my_clock`, `my clock`, `My-Clock` and `my-clock`) would share an app id, so only one is used: a built-in, else the one Managr already made an app for, else the one named with letters, digits and dashes alone, else the first by name. `managr check` and Preferences say which.

Where mods live:

- **Your mods:** `~/.config/managr/mods/<name>/`. Put new mods here. A mod here with the same name as a built-in one replaces it: Preferences › Mods › Edit a Copy makes one to work on, and Use Built-in moves it to the Trash.
- **Built-in mods:** inside the app, at `Managr.app/Contents/Resources/mods/`. Don't edit these.

Everything of yours is in `~/.config/managr/`: `settings.json` (section 2a), `mods/`, and `storage/`, where Managr keeps what mods save (Managr's to write: don't edit it while Managr runs). Beside them Managr rewrites on every start `AGENTS.md` (this spec), `CLAUDE.md` (pointing at it; only if there's none of your own), `gpui-kit.d.ts` (the elements) and `managr.d.ts` (the `managr` module), for editors and coding agents. Keep your own notes in `AGENTS.local.md` there, which Managr never touches. A mod of yours that fails gets a `<name>.error` beside it in `mods/` (section 9), and one that imports `"managr/ui"` gets a `managr/` folder of Managr's in its own (section 6c). If `~/.config/managr` is a link (a dotfile manager's), Managr uses the folder it leads to; it never writes through a link inside it, such as a linked `mods/`.

Mods reload when you save, once they have loaded. A new folder is picked up the next time a place asks for it.

## 2. `mod.json`

```json
{
  "spec": "0.6",
  "title": "Pomodoro",
  "icon": "timer",
  "launch": true,
  "stack": ["titlebar", "pomodoro"]
}
```

| Field | Required | Meaning |
| --- | --- | --- |
| `spec` | yes | The spec version the mod was written for, as a string: `"0.6"`. |
| `title` | yes | Shown in Preferences and on tiles. Use sentence case: "Next meeting", not "Next Meeting". |
| `description` | no | One line saying what the mod shows, in sentence case ("Today's date and next event"). Preferences shows it under the mod's title, in its list and on the mod's page. |
| `icon` | yes | A [Lucide](https://lucide.dev/icons) icon name, such as `timer`, `music` or `calendar`. Shown in Preferences and wherever the mod is listed. |
| `card` | no | For rail items (section 8): `false` shows just the mod's title on hover instead of its card. |
| `launch` | no | `true` if the mod can be opened by itself as a tile. While it's switched on, Managr makes it an app in `~/Applications/Managr`, named by `title` with `icon` as its icon, and its menu bar item offers to open it (section 8). |
| `popOut` | no | For a launchable mod placed as a rail item (section 8): `false` keeps Open as Window out of its card and its right-click menu. On by default. |
| `length` | no | For a mod placed as a rail section (section 8a): how long it is along the rail, in points at the standard icon size (40). Managr scales it with the icon size in use (1.2 times at 48, 0.8 times at 32); a section's `size` in the rail's settings overrides it. Without it, the section is as long as the mod draws. |
| `tile` | no | `{ "width", "height" }` in points, each 200 or more: the size its tile opens at. `managr check` refuses a smaller one, and Managr ignores it. Without it, a new tile fits what the mod draws, at its own width (at most 468) and height, and keeps that width as its narrowest. |
| `surface` | no | How the mod's own box looks. See section 6a. |
| `settings` | no | What the user can change, with defaults. See section 2a. |
| `capabilities` | for some calls | What the mod uses that macOS asks permission for. See section 2b. |
| `provides` | no | `"spaces"`: this mod is the spaces provider (section 6a). It may share `spaces.*` keys and takes requests from `nextRequest()`. |
| `writes` | no | Other mods' settings blocks this mod may change with `setSetting(key, value, block)`, such as `["windows"]`. |
| `opens` | no | The mods this one opens with `openSurface()`, such as `["popover", "app-menu"]`: Preferences › Mods lists them with the host that shows this mod. |
| `stack` | no | Makes this mod a stack of others, drawn top to bottom in one tile. Each entry is a mod name, or `herdr:<name>` for one of herdr's mods. A stack doesn't need its own `main.js`. Put `titlebar` first to give the tile a title strip you can drag. |
| `host`, `service`, `fixed` | no | For Managr's own mods: `true` makes the mod always on (it can't be switched off). `host` marks a place mods go (the rail, popovers), `service` a mod that draws nothing and needs no `main.js` (`windows`), `fixed` a mod that's part of Managr (the window preview, Preferences). |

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
| `needs` | no | `"spaces"`: the setting means something only with a spaces provider, so Preferences offers it only while one is on (a value you set stays either way). Or the name of another of the mod's settings: this one means something only while that one is on (a switch that's on, or any other set to something other than `null`, empty or `false`), so Preferences shows it disabled until then (`"position": { …, "needs": "length" }`). `managr check` refuses a `needs` that names neither. |

Preferences gives each mod a page of its own, drawn from this schema: a `boolean` is a switch, a `choice` a list to pick one from, a `number` or `string` a field (a number checked against `min` and `max`, an empty field unset), each labelled by its `title` (the words before the first comma, semicolon, colon or full stop; the rest goes under it). `list` and `object` settings are edited as text, in the mod's block of settings.json. So write titles that read as labels: "Show seconds", "Refresh every, in seconds".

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

A mod declares what it uses that macOS asks permission for, network facts (which macOS doesn't guard, but are yours), the one request Managr makes for a mod (the public IP), and what Managr answers itself that says what you're doing or acts for you (window titles, the Dock's badges, signals, herdr's agents, other apps, other mods' shared values, Managr's own settings). A call that needs a capability the mod hasn't declared is refused with an error saying what to add.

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
| `location` | `wifiName()` | Location (macOS gives an app the Wi-Fi network's name only with it) |
| `network` | `wifiInfo()`, `networkRates()` | None (Preferences shows it as sensitive: your IP address, router and traffic) |
| `publicIP` | `publicIP()` | None (Preferences shows it as sensitive: it asks Cloudflare for your public address when you click) |
| `clipboard` | `cx.write_to_clipboard(text)` (writing only; no mod can read the clipboard) | None (Preferences shows it as sensitive: it replaces what you copied last) |
| `windows` | `windows()`, `raiseWindow()` | None of its own: Managr reads them with its window access. Titles show what you're reading and writing |
| `badges` | `dockBadges()` | None of its own (Managr's window access) |
| `signals` | `signals()`, `openSignal()`, `dismissSignal()` | None. Opening a signal runs its action, which can be a command |
| `agents` | `agents()`, `focusPane()` | None |
| `controlApps` | `activateApp()`, `hideApp()`, `quitApp()`, `closeTile()` | None. `activateApp()` opens any app that isn't running |
| `shared` | `shared(key)` for any key; `settings(block)` for any block | None. Without it, a mod reads only the rail's keys (`rail.frame`, `lit`, `app-drag`, `app-drop`), providers' (`spaces.current`) and keys under its own name, and only its own settings and Managr's own blocks |
| `managrSettings` | `setSetting(key, value, block)` for a block of Managr's own: `managr` or a built-in mod's (`rail`, `popover`, `windows`…), which `writes` must list too (or, for your copy of a built-in such as `rail`, its own block, which is Managr's) | None (Preferences shows it as high risk: the rail's sections and routes, hiding the Dock) |

Built-in mods don't need the last seven: Managr's own code answers them. They declare them anyway, so a copy of one (Edit a Copy, a mod you add) keeps working, and `managr check` refuses them undeclared, built-ins included, as Managr refuses them for a mod you add.

Some verbs no mod you add gets, whatever it declares: `quit()`, quitting or hiding Managr with `quitApp()` or `hideApp()`, `openSetup()`, and AppleScript to Managr or its tiles. `managr check` refuses the first three for every mod. `closeWindow()`, `moveWindow()`, `setFrame()`, `setVisible()` and `ignoreMouse()` act only on a window of the mod's own (its tile or surface), never one it's embedded in; `closeSurface()` closes only a surface the mod opened; `openTile()` opens only mods `tiles()` lists. A check can't tell where a mod will be drawn, so it doesn't refuse those.

The built-in `wifi` mod declares `network`, `location`, `publicIP` and `clipboard` and is the example to read for all four (section 8, Rail items). Built-in mods may write the clipboard without declaring it, but your copy of one (Edit a Copy) is a mod you add, so `wifi` declares it for its copies.

`appleScript()` scripts must name every app they talk to, as `application "Name"` or `application id "bundle id"` (`app` works too; "System Events" is `com.apple.systemevents`), and each must be declared as `automation:<bundle id>`. Managr refuses, before running anything:

- a script that names no app, or names one only at run time (`application someName`, `application ("Mu" & "sic")`);
- an app that isn't declared, or a name no installed app has;
- Managr itself or one of its tiles, even under `automation:*`;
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
      .hover((s) => s.bg(t.hover))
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
| `theme()` | `{ dark, rail, column, fg, muted, dim, border, tile, alert, quiet, onAlert, …, font, type, radius, space, component }` | The theme in use (section 6b), for the current appearance. Colors are hex strings: `fg` for main text, `muted` for secondary text, `dim` for hints and placeholders, `border` for lines, `tile` (a see-through wash) for an icon-shaped background on the rail, `alert` (red) for what wants you, like today's date, `quiet` (grey) for a count that has news, `onAlert` (white) for text on either; more roles (`surface`, `hover`, `accent`, `danger`…), the font, the type scale, the radius and space scales and component tokens are in section 6b. Use these, never hard-coded colors, so light and dark, and every theme, work. |
| `settings(block?)` | `{ [key]: value }` | This mod's settings: its schema's defaults, then the user's values. See section 2a. With a block, another mod's: open for Managr's own (`managr`, `rail`, a built-in mod's); any other needs the `shared` capability, even one `writes` lists. |
| `checking()` | `boolean` | True while `managr check` loads the mod (section 9), false in Managr. Skip side effects with `if (checking()) return;`. During a check, verbs that act on the world do nothing and warn, and `settings()` gives the defaults. |
| `props()` | `{ place, size?, width, height, icon?, app?, name?, window?, title?, surface?, length?, side?, small?, frame?, rail? }` | Where this copy of the mod is, and how big. `icon` is the app icon's shape (`{ size, radius, inset }`) in the rail, and the small icons' size (a number) in a section; `window` a popover's window; `surface` a surface's id; `length`, `side`, `small`, `frame` and `rail` a section's, with the section's own `props` merged in. See section 8, "`props()` in each place". Call it in `render`: it changes as the rail or window resizes. |
| `appleScript(source)` | `Promise<string>` | Runs AppleScript and resolves to its result as text. macOS asks the user once per app before Managr may control it. Rejects if the user refuses. Needs `automation:<bundle id>` for every app it names (section 2b). |
| `events(from, to)` | `Promise<Event[]>` | Calendar events overlapping `[from, to)`, in **seconds** since 1970, all-day ones first. Each has `{ title, start, end, allDay, calendar, color, location }`. macOS asks once for calendar access. Needs the `calendar` capability. |
| `windowImage(id, maxWidth)` | `Promise<{ path, width, height }>` | A picture of a window, at most `maxWidth` pixels wide. Draw it with `image(path)`. Sizes are in pixels: halve them for points on a Retina screen. Needs the `screenRecording` capability. |
| `openPreferences(page?)` | `null` | Opens Managr's Preferences (the Preferences rail item uses it); `"ai"` opens it at Mods › New Mod with AI…. |
| `windowAccess()` | `{ status, page, byHand, url }` | Whether Managr may read other apps' windows, checked now (it can change at any time; nothing asks): `"allowed"`, `"partial"` (macOS 27.3 and later, allowed for some apps only: Choose Apps) or `"denied"`. `page` is what System Settings calls the page on this macOS (Accessibility on 26, Device Control and Data Access on 27.0 to 27.2, System & App Protection Override from 27.3), `byHand` whether Managr is added there by hand in several steps (27.3 and later) rather than switched on, `url` the page's link. |
| `setupState()` | `{ done?, later?, windows?, existing?, at? } \| null` | What Managr's setup did: `null` before it ran, `done` once finished (or Managr was set up before setup existed), `later` after Set Up Later, `windows: "skipped"` after Not Now. |
| `openSetup(step?)` | `null` | Opens Managr's setup card beside the rail, at `"rail"`, `"windows"`, `"dock"` or `"finished"` when given (any other step throws; the gear uses it while window access is skipped). Only Managr's own mods: a mod you add is refused. |
| `tiles()` | `[{ name, title, popOut }]` | The mods that open as tiles (`launch`), switched on. `popOut` is false when the mod's `mod.json` says `"popOut": false`. In a check, every launchable mod, as on a fresh Managr. |
| `openTile(name)` | `null` | Opens a mod (by folder name) as a tile. Throws for a mod that isn't there or is switched off; from a mod you add, for one `tiles()` doesn't list. |
| `quit()` | `null` | Quits Managr. Only Managr's own mods: a mod you add is refused, whatever it declares (`closeWindow()` closes its own window). |
| `signals()` | `[{ source, id, kind, title, detail?, urgency?, app?, created, updated, actions? }]` | The live signals sent to Managr's bus (things that want you), most urgent first, without the ones you dismissed. `app` is the bundle id a signal belongs to; without one it belongs to no app on the rail. |
| `openSignal(source, id)` | `null` | Runs the signal's first action: opens its URL, brings its app forward, focuses its herdr pane or runs its command. |
| `dismissSignal(source, id)` | `null` | Hides the signal until its sender sends it again with a newer `updated`. |

The three signal functions need the `signals` capability (section 2b).
| `closeWindow()` | `null` | In a tile: closes the tile's window. A mod you add closes only a window of its own (its tile, or a surface it's the mod of); embedded with `Mod()` (a rail section, a popover's content) it's refused. |
| `moveWindow()` | `null` | In a tile: starts dragging the window. Call it from `on_mouse_down`. A mod you add acts only on a window of its own (its tile or surface): embedded with `Mod()` it's refused. |
| `setSetting(key, value, block?)` | `null` | Saves one of this mod's settings in `settings.json` (`null` clears it), keeping the user's comments. Another mod's block only if `writes` lists it; a block of Managr's own (`managr`, or a built-in mod's such as `rail`) needs the `managrSettings` capability too. Throws if the save fails. |

## 4a. More of the `managr` module

The built-in mods (the rail, apps, popovers, menus) are written with the same module. These calls are for mods that draw surfaces of their own or work with apps and windows, or provide spaces. Points are measured from the main screen's top left.

| Call | Returns | Notes |
| --- | --- | --- |
| `screens()` | `[{ frame, visible, main }]` | Each screen, the main one first: the whole screen and the part the menu bar and Dock leave. Rects are `{ x, y, width, height }`. |
| `pointer()` | `{ x, y, buttons }` | Where the pointer is on screen, and the buttons held anywhere (bit 1 left, bit 2 right). A pop-up closes itself on a press outside it. |
| `openSurface(mod, { frame?, props?, key?, fit? })` | `number` | Opens a mod as a pop-up surface over other windows (never over Managr's own approval windows: Preferences while it's key, setup's card), at `frame`. `props` reach its `props()`, with `surface` (its id). A `key` replaces the surface open under it. `fit` sizes the window to what the mod draws: `"start"` (or `true`) keeps its top, `"end"` its bottom, `"center"` its middle. Returns its id. |
| `openSurfaceKey(key)` | `string \| null` | The mod open as a surface under `key`, or `null`. |
| `closeSurface(id)` | `null` | Closes a surface. One already closed is fine. A mod you add closes only surfaces it opened itself. |
| `setFrame(rect)` | `null` | In a surface: moves and sizes its window. A mod you add acts only on a window of its own (its tile or surface): embedded with `Mod()` it's refused. |
| `setVisible(visible)` | `null` | In a surface: shows or hides its window. Hidden, it keeps running. A mod you add acts only on a window of its own (its tile or surface): embedded with `Mod()` it's refused. |
| `ignoreMouse(through)` | `null` | In a surface: while `true`, clicks pass through its window to what's under it. A mod you add acts only on a window of its own (its tile or surface): embedded with `Mod()` it's refused. |
| `surface(mod)` | `{ radius, edge, shadow, … } \| null` | A mod's box: its `mod.json` `surface` with the user's overrides, or `null` when it declares none. |
| `modTitle(name)` | `string` | A mod's title, or its name. |
| `modLength(name)` | `number \| null` | A mod's `length` from its `mod.json` (points at the standard icon size), or `null`. |
| `windowClear()` | `boolean` | Whether the window the mod is drawn in is clear to act in: on screen, the key window, and no window of any app (Managr's own included) over it. Only frames and the window order are read, never what another window shows. `managr/ui`'s guarded buttons arm on it (section 6c). `true` in a check. |
| `windowFrame()` | `Rect \| null` | The frame of the window the mod is drawn in, in points from the main screen's top left. `managr/ui`'s guarded controls wait again when it moves. A fixed frame in a check. |
| `windowCoveredBy()` | `string \| null` | The name of the app whose window covers the mod's window (the frontmost that overlaps it), or null. Only apps' names, never windows' titles, so no Screen Recording. Guarded controls show it in their hint. Null in a check. |
| `modEnabled(name)` | `boolean` | Whether a mod is switched on (Preferences › Mods; Managr's own always are). A switched-off mod doesn't load anywhere: routes skip it, and `Mod()` draws nothing for it (one loaded before unloads within a second, its timers stopped, and the values it last shared are cleared). A container leaves its place out: the rail drops a switched-off mod's section and its line, and items that are off. |
| `shared(key)` | any | A value mods share (`null` if unset), kept in memory while Managr runs. Any mod reads the rail's keys (`rail.frame`, `lit`, `app-drag`, `app-drop`), a provider's (`spaces.current`) and keys under its own name; another mod's key needs the `shared` capability. |
| `share(key, value)` | `null` | Sets a shared value; `null` clears it. A mod shares only keys under its own name: `<name>` or `<name>.…` (`pomodoro.left`, as `wifi` shares `wifi.history`). The rail's keys (`rail.frame`, `lit`, `app-drag`, `app-drop`) are Managr's own mods' alone, and `spaces.*` the switched-on spaces provider's (section 6a). Any other key throws, saying why; clearing a key that isn't the mod's does nothing. A name with a dot in it owns no keys. A built-in drawn inside a mod you add shares nothing (its writes are dropped, so it still opens its cards). Your copy of a built-in keeps its name, so it owns that name's keys, but not the rail's: your copy of the rail or of `apps` doesn't light the item whose card is open, and your copy of the rail doesn't tell setup's card where it is (those writes are dropped, and the log says so once); a copy may still clear `lit`, as the popover does when it closes. Your copy of `apps` shares `app-drag` and `app-drop`, so dragging between its groups still works. `managr check` refuses the same keys. |
| `route(bundle, place)` | `string \| null` | Which mod the routes give an app in `"rail"` or `"popover"`, or `null` for none. |
| `wifiName()` | `Promise<string \| null>` | The Wi-Fi network's name. `null` when Location isn't allowed, Wi-Fi isn't connected, or macOS won't say. The first call makes macOS ask for Location (Managr's for a built-in mod, your mod's helper's for yours); that call answers `null`, and later ones the name once allowed. Needs the `location` capability. |
| `wifiInfo()` | `Promise<{ ssid, rssi, noise, channel, band, width, txRate, security, interface, ip, router } \| null>` | The Wi-Fi link, or `null` when Wi-Fi is off or not joined. `rssi` and `noise` in dBm, `band` `"2.4"`, `"5"` or `"6"` (GHz), `width` the channel's width in MHz, `txRate` the link speed in Mbps, `security` in words ("WPA2 Personal"), `ip` the interface's IPv4 address and `router` its default route's router (both `null` when there's none). `ssid` is the network's name only for a built-in mod that also declares `location`, once Location is allowed; it never asks (use `wifiName()` for that), and is `null` otherwise. IPv4 only: on a network without an IPv4 default route, `router` is `null`. No public IP address: that's `publicIP()`. Needs the `network` capability. |
| `networkRates()` | `{ interface, up, down } \| null` | Bytes a second sent (`up`) and received (`down`) on the primary interface (the default route's), from its counters, since this copy of the mod last called it (each loaded copy, such as a rail item and its card, keeps its own reading); `up` and `down` are `null` on a copy's first call and right after the interface changes. Calls under half a second apart get the last answer again. `null` without a network (or without an IPv4 default route). Call it from a timer, not while drawing. Needs the `network` capability. |
| `publicIP()` | `Promise<{ ip, family, at } \| null>` | Your public IP address, as the internet sees it: one HTTPS request to Cloudflare (`https://1.1.1.1/cdn-cgi/trace`), made when called. `family` is `"IPv4"` or `"IPv6"`, `at` when it answered (milliseconds since 1970). `null` when the request fails (no network, a timeout of 5 s, an answer that isn't an address) or comes under a second after the last. Nothing else is sent (no cookies, a plain User-Agent) and Managr keeps nothing: call it when the person asks (a Show button), never on a timer or at load, and don't store or `share()` the answer. During a check it does nothing and answers `null`. Needs the `publicIP` capability. |
| `hasIcon(name)` | `boolean` | Whether Managr ships that Lucide icon. |
| `zoneTime(zone, at?)` | `{ offset, abbreviation, dst, name }` | A time zone at a moment, from macOS's time zone database (the runtime has no `Intl`): `offset` in minutes ahead of UTC (`540` for `"Asia/Tokyo"`, `-240` for `"America/New_York"` in summer), `abbreviation` as macOS gives it (`"EDT"`, or `"GMT+9"` where it has no common one), `dst` whether daylight saving time is on, and `name` as macOS knows it. `zone` is a name like `"Europe/Paris"`, or `null` for this Mac's; `at` is milliseconds since 1970 (`Date.now()` if omitted). Throws for a zone macOS doesn't know. A clock's local time there is `new Date(at + offset * 60000)` read with the `getUTC…` methods. |
| `apps()` | `[{ name, bundle, icon, active, hidden, helper }]` | Running apps that show in the Dock, in launch order. `icon` is a path for `image()`; `helper` marks macOS helpers most surfaces leave out. |
| `appIcon(bundle, size?)` | `string \| null` | An app's icon, running or not, as a path for `image()`, rendered for `size` points (40 unless given). |
| `appName(bundle)` | `string` | An app's name, or its bundle id if it isn't installed. |
| `activateApp(bundle)` | `null` | Brings an app forward, opening it if needed. Needs the `controlApps` capability. |
| `hideApp(bundle)`, `quitApp(bundle)`, `revealApp(bundle)` | `null` | Hides an app, quits it, or shows it in the Finder. Hiding and quitting need the `controlApps` capability; quitting Managr itself is only Managr's own mods'. |
| `frontWindow(pid)` | `number \| null` | The window server id of an app's front window, or `null` when it has none on screen. |
| `windows()` | `[{ id, pid, bundle, app, title, frame, minimized, focused }]` | Every regular app's standard windows, read by Managr itself through Accessibility, with no window engine: apps in launch order, each app's windows front to back. `id` is the window server id (what `windowImage()` and `raiseWindow()` take, and a spaces provider's window ids); `frame` in screen points; `focused` is the front app's main window. Kept live as windows open, close, move, retitle and minimize. Only the current macOS Space's windows; empty without Accessibility, and in tiles. Needs the `windows` capability. |
| `raiseWindow(id)` | `boolean` | Brings a window from `windows()` forward (unminimized, raised) and its app to the front; `false` when no window has that id. Needs the `windows` capability. |
| `appOrder()` | `string[]` | The order apps were dragged into, as bundle ids. Apps not in it go after. |
| `setAppOrder(order)` | `null` | Saves that order. |
| `dockBadges()` | `Promise<[{ name, badge }]>` | The badges the Dock shows, by the Dock item's title. Needs the `badges` capability. |
| `tabs(bundle)` | `Promise<[{ window, index, title, url, active }] \| null>` | A browser's tabs, through Apple Events. `null` for an app that isn't a browser Managr knows. |
| `focusTab(bundle, tab)` | `null` | Brings a tab from `tabs()` and its window to the front. |
| `provider(kind)` | `string \| null` | The switched-on mod that provides `kind` (`"spaces"`), or `null`: then there are no spaces anywhere, and the rail is a Dock (section 6a). |
| `request(kind, verb, args?)` | `string` | Asks the switched-on provider of `kind` to do something, and returns its name. For `"spaces"`: `switch { index }`, `moveWindow { window, index }` (a window server id), `bring { window, index }` (moved there and focused, without switching), `focus { window }` (showing its space first). Throws when no provider is on or it isn't taking requests. |
| `nextRequest()` | `Promise<{ verb, args, from, at }>` | For a mod with `provides`: the next request for it (`from` is the asking mod). Loop on it in `cx.spawn`. Requests older than 2 seconds are dropped. |
| `tileOf(windowTitle)` | `{ name, title, icon } \| null` | The mod a tile window shows, by the window's title. |
| `closeTile(pid)` | `null` | Closes a tile by its process id (only a tile: any other process is refused). Needs the `controlApps` capability. |
| `agents()` | `[{ terminal, name, detail, folder, activity, is_agent, place }]` | herdr's agents and terminals. `activity` is `blocked`, `error`, `working`, `done` or `idle`. Needs the `agents` capability. |
| `asksWaiting()` | `boolean` | Whether herdr's Asks panel is installed and has something waiting. |
| `focusPane(terminal)` | `null` | Shows a herdr terminal and brings Herdr forward. Needs the `agents` capability. |

Preferences (the `managr-preferences` mod) also gets calls for editing other mods' settings, switching mods on and off, copying them, and permissions. They exist only for that mod; any other mod that imports them fails to load. The `setup` mod, likewise, has its own: `askWindowAccess()` (asks macOS once with its prompt, then opens the System Settings page), `saveSetupState(patch)` and `dockEdge()`.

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

Mods should look like part of Managr. These are the design's rules (`docs/design/2026-12-23/components.md` in Managr's repo), and they hold whether you draw with `managr/ui` (section 6c) or by hand:

1. **No colour, size, radius or font of your own.** Read them all from `theme()` (section 6b): roles for colours, `type` for text, `component`, `radius` and `space` for sizes. Light and dark need no code: `theme()` gives the right side. The rail and popovers already have a fill, so a mod has none of its own unless it needs one (a group of rows in `raised`, a hovered button).
2. **Heights are minimums.** Use `.min_h(c.row.height)`, not `.h(…)`, so a theme with bigger text makes a row taller instead of clipping it.
3. **Line height is 1.25 times the text size**, rounded. `.line_height()` takes a multiplier (section 7), so `.line_height(1.25)`.
4. **Status colours never fill.** `done`, `warning`, `danger`, `working`, `blocked` and `idle` colour text and icons, always beside a word. `alert` and `quiet` fill badges only: `alert` is what wants you, never an error (that's `danger`).
5. **One primary button per view**, in `accent`. Quiet buttons are `control`.
6. **Text lines up.** A row pads itself by `component.row.paddingX`, and titles, headings and notes outside a group pad themselves by the same amount.
7. **Sentence case for text, Title Case for buttons** ("Nothing playing", "Open Settings"). A label ends in "…" when it leads to more steps. No exclamation marks, no emoji.
8. **A component is a shortcut.** Drawing the same elements with the same tokens must look identical to `managr/ui`'s.

More:

- **Type:** `type.body` (13) for rows and fields, `type.label` (13, 500) for text on controls, `type.headline` (13, 600) for a card's title or a section's heading, `type.title` (15, 600) for a window's heading, `type.footnote` (11) for subtitles and notes, `type.caption` (10, 600) for badges. Don't set a font: `theme().font` is the system font unless a theme says otherwise.
- **The rail is small.** At 40 × 40, show one glyph or one button, centered.
- **Popovers:** padding `component.card.paddingX` and `paddingY`. Never wider than `props().width`. Let height follow your content.
- **Tiles:** pad your content by `component.tile.padding` at the sides and bottom and give it a natural size when first drawn (`props().height` is 0), because the window fits itself to that, and keeps its width as its narrowest. After the tile settles, fill `props().width` and `props().height`.
- **Arrows and windows:** `arrow-up-right` (a plain arrow, on a button) means the click leaves Managr (a web page, another app's settings). `picture-in-picture-2` means "open in its own window": a card or view opening its mod's tile, as Open as Window does (managr/ui's `POP_OUT_ICON`). Don't use either for anything else, and don't swap them.
- **Hover:** something clickable gets `.hover((s) => s.bg(t.hover))`, pressed `t.selected`, and rounded corners. Something that isn't clickable has no hover.
- **Empty and error states** are a short sentence in `t.dim` (an error's icon in `t.danger`), in plain words that say what to do: "Allow Managr to control Music when asked." Never show a raw exception as the only content if you can explain it. If only part of a card is missing, keep the rest and explain in place.
- **Charts** are drawn by the mod: bars in `t.chartA`, a second series in `t.chartB`, zero as a 2-high mark in `t.border`. The colours are for looks, so every chart keeps its label and number. A chart never uses `accent` (it isn't clickable) or `alert` (it doesn't want you).
- **One mod's own look** is a scoped override in a theme, never a new token: the theme's `mods` block (section 6b, "One mod's own look"). Your mod just reads `theme()`; the overrides for it are already in what it gets.

## 6a. Your box, and only your box

Every mod owns its box: how it looks, and everything inside it. Nothing outside reaches in, and a mod never reaches out. A mod that hosts others (the rail, a popover, a tile) gives each child a slot, the way a page hosts an iframe (section 8b).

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

Hosts have boxes too (section 8). The rail reads its own surface with `surface("rail")` and draws it; to change how the rail looks, override its `surface` in `settings.json`. The rail's corners and the popover's are the theme's (`component.rail.radius`, `component.card.radius`) unless your `surface` gives a `radius`. In a popover's card, a mod whose `surface` asks for a box gets one: the popover frames it with that radius and edge (no shadow: the design has one, the rail's).

### Spaces providers

There are spaces only while a **spaces provider** is on: a mod with `"provides": "spaces"` in its mod.json, switched on. Managr 0.1 ships none: this is the hook for one you add, such as a Rift mod talking to a Rift you run yourself. `provider("spaces")` names it, or is `null`. Without one, the rail is a Dock (its sections: apps and items), and nothing anywhere talks of spaces: no spaces strip, no space names on windows, no space settings in Preferences (`needs`). A mod that shows anything about spaces checks `provider("spaces")` first.

**Facts.** The provider shares the space shown under `spaces.current` (only it may share `spaces.*` keys):

```js
share("spaces.current", {
  index: 0,                 // the space shown
  name: "Main",
  apps: ["com.apple.Safari"],  // bundle ids with windows there, in window order
  windows: [12345],         // their window server ids (windows()'s `id`)
  elsewhere: ["com.apple.Music"], // bundle ids with windows only on other spaces
  spaces: [                 // every space, in order
    { index: 0, name: "Main", active: true,
      windows: [{ id: 12345, pid: 501, bundle: "com.apple.Safari", app: "Safari", title: "Start", focused: true, frame: { x: 0, y: 0, width: 800, height: 600 } }] },
  ],
  at: Date.now(),           // when shared
});
```

Each window is shaped as `windows()` has them, its `id` the window server id. Share it again at least every second while your mod runs (with a fresh `at`), and soon after the space changes. Switching your mod off clears the value at once, and readers ignore a value more than 3 seconds old anyway; share `null` when you know there's no space. With a provider, the rail's running apps (the running section's, section 8a) are that space's: its windows' apps, then running apps with no windows anywhere. Without one, "here" is every running app with a standard window (`windows()`).

**Verbs.** Others ask with `request("spaces", verb, args)`: `switch { index }`, `moveWindow { window, index }`, `bring { window, index }` (moved there, then focused, without switching), `focus { window }` (a window on another space: show that space, then the window). The provider takes them in a loop:

```js
cx.spawn(async (cx) => {
  for (;;) {
    const { verb, args } = await nextRequest();
    // …do it, then
    cx.notify();
  }
});
```

Only the switched-on provider receives requests, and `spaces.current` reads only as it shared it. With more than one on, a built-in one wins, then the first by name. Preferences › Mods notes which mod gives the rail its spaces. Any mod may `request()`; the provider decides what to do. To show it in the rail, place it as a section (`{ "mod": "<its name>" }`, section 8a); the default rail, with no `sections` set, places it after the apps. It's drawn as any section mod, with the icon size of the items (`props().small` says how the small icons lie); it reads windows with `windows()` and talks to its window manager itself.

## 6b. Themes

Managr's look is a **theme**: a JSON file of tokens in three tiers, the way design systems such as PrimeVue's are built.

1. **`primitive`**: the raw values. Colour groups (`"gray": { "900": "#272524" }`, or one colour, `"white": "#ffffff"`), `font` (`family`), `type` (the type scale), and the `radius` and `space` scales, in points. Only literal values here.
2. **`semantic`**: what each colour is for, in light and dark. A role is a colour or a reference to a primitive (`"{gray.900}"`), one value for both appearances, or `{ "light": …, "dark": … }`.
3. **`component`**: sizes of the things mods draw, as numbers or references to numeric primitives (`"{space.4}"`).

A reference is the whole value, `"{group.step}"`, and always names a primitive: roles and tokens never refer to each other, so changing a primitive changes everything built on it. Colours are `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`. A theme file may have `//` and `/* */` comments, like settings.json, and a `description`.

Managr's own theme, `managr`, ships in the app (`app/theme/managr.json` in the repo): warm greys and a blue accent, from the design of 2026-12-23. **A theme may be partial**: it's laid over Managr's, object by object, so anything it leaves out is Managr's. A role given as one value sets both appearances; `{ "dark": … }` alone keeps Managr's light. A primitive changed in your theme moves every one of Managr's roles and tokens that refer to it.

### Picking one

Your themes are `~/.config/managr/themes/<name>.json` (letters, digits, `-` and `_` in the name). The `theme` setting in settings.json's `managr` block picks one; unset, it's `managr`:

```json
{ "managr": { "theme": "ocean" } }
```

Managr also ships `loud`, a test theme (magenta, square corners, Comic Sans): pick it with `"theme": "loud"`, and anything that still looks like Managr isn't reading a token. A file of yours called `loud.json` takes its place.

It's the `managr` block, not a mod's, because a theme is all of Managr's look, its own windows too, with or without the rail. Changes to the setting or the file apply within a second. A file of yours called `managr.json` isn't used: that name is Managr's own theme.

A theme Managr can't use (an unknown key, a bad colour, a reference to nothing, JSON that doesn't read) isn't used at all: Managr uses its own, writes `<name>.error` beside the file saying why (gone once it's fixed), says so in its log and shows it in Preferences › Theme. A theme named by the setting that isn't there is shown the same way. Managr reads a linked `themes/` folder or theme file but never writes through a link: in a linked `themes/` folder there's no `.error`, only the log and Preferences (a linked file in a real folder still gets its `.error` beside it).

Check a theme before you pick it: `managr check ~/.config/managr/themes/<name>.json` (section 9) reports unknown keys, bad colours and references to nothing, and exits 0 when Managr would use it.

### What a theme has

Semantic roles, each in `theme()` under the same name:

| Role | For | Managr's |
| --- | --- | --- |
| `rail` | The rail's fill, a sidebar's | warm grey, a step darker than `surface` |
| `column` | Same as `surface`, for code that reads it; use `surface` | |
| `surface` | Cards, menus and windows | near-white, dark grey |
| `raised` | The solid box that holds rows (a section) | white, a step lighter in dark |
| `field` | Inside of a text field | white, near-black |
| `fg` | Main text | near-black, near-white |
| `muted` | Secondary text: values, subtitles, notes | |
| `dim` | Hints, placeholders | |
| `disabled` | Text and icons of something that can't be used | mid grey |
| `border` | Lines between rows, around cards | |
| `input` | A field's outline, a switch's track when off, a close button | stronger than `border` |
| `focus` | The keyboard focus ring | blue |
| `control`, `controlHover` | A quiet button's fill, at rest and hovered | grey |
| `accent`, `accentHover` | The primary button and a switch that's on; hovered | blue |
| `onAccent` | Text on `accent` | white |
| `solid`, `onSolid` | A window's close button under the pointer, and its `x` | `fg`, and white (light) or the rail (dark) |
| `hover` | A see-through wash under the pointer | |
| `selected` | A wash behind the current or pressed row | |
| `tile` | Same as `selected`: behind the rail's current item | |
| `selection` | Selected text | a blue wash |
| `alert` | A badge for what wants you; never errors | red |
| `quiet` | A badge that has news | grey |
| `onAlert` | Text on `alert` or `quiet` | white |
| `danger` | Error and destructive text and icons | red |
| `warning` | Warning text and icons | amber |
| `working`, `blocked`, `done`, `idle` | Something running, waiting on you, finished, resting: text and icons | blue, red, green, `dim` |
| `chartA`, `chartB` | Chart marks: the first series and the second | teal, purple |
| `iconBlue`, `iconGreen`, `iconOrange`, `iconPurple`, `iconTeal`, `iconGray` | Icon tile fills (none is red) | |
| `onIcon` | The glyph on an icon tile; a switch's knob when off | white |

The type scale, `primitive.type` (`theme().type`), each `{ size, weight }`: `title` (15, 600), `headline` (13, 600), `body` (13, 400), `label` (13, 500), `footnote` (11, 400), `caption` (10, 600). Line height is 1.25 times the size. The font is `primitive.font.family` (`theme().font`), `".SystemUIFont"` (San Francisco). The scales `primitive.radius` (`xs` 2, `sm` 4, `md` 6, `lg` 8, `xl` 10, `2xl` 12, `3xl` 14, `4xl` 18, `full` 999) and `primitive.space` (`"1"` 2, `"2"` 4, `"3"` 6, `"4"` 8, `"5"` 10, `"6"` 12, `"8"` 16, `"10"` 20, `"12"` 24) may have more steps than these; the type scale's steps are fixed. Managr's colour groups are `gray` (50 to 950), `white`, `black`, `red`, `blue`, `green`, `amber`, `orange`, `purple`, `teal` and the washes `blackA`, `whiteA`, `blueA`, but a theme may name its own.

Component tokens (`theme().component`), in points. Heights are minimums (section 6):

| Token | Managr's | |
| --- | --- | --- |
| `line.width` | 1 | Lines and outlines |
| `focus.width`, `focus.gap` | 3, 1 | The focus ring, and its gap outside the control |
| `icon.size`, `icon.smallSize`, `icon.largeSize` | 16, 12, 20 | Icons: in a row, on a button, in an empty state |
| `icon.tileSize`, `icon.tileGlyph`, `icon.tileRadius` | 22, 14, 6 | An icon tile |
| `row.height`, `row.actionHeight`, `row.tallHeight` | 28, 36, 48 | A row; with a button or switch; with a subtitle |
| `row.radius`, `row.paddingX`, `row.gap` | 6, 12, 8 | |
| `button.height`, `button.largeHeight` | 24, 30 | A button; the last action in a card or form |
| `button.radius`, `button.largeRadius`, `button.paddingX`, `button.gap` | 6, 999, 12, 4 | |
| `switch.width`, `switch.height`, `switch.radius`, `switch.knobWidth`, `switch.knobHeight` | 36, 18, 999, 20, 14 | A switch |
| `field.height`, `field.radius`, `field.paddingX` | 28, 6, 8 | A text field |
| `badge.height`, `badge.radius`, `badge.paddingX`, `badge.dot` | 16, 999, 4, 8 | A count badge (its height is also its least width), or a dot |
| `menu.width`, `menu.padding`, `menu.radius` | 220, 4, 10 | A menu |
| `card.width`, `card.radius`, `card.paddingX`, `card.paddingY` | 276, 18, 12, 12 | A popover's card |
| `section.gap`, `section.headingGap`, `section.radius`, `section.paddingY` | 12, 6, 10, 4 | A group of rows: apart, to its heading, its corners, inside top and bottom |
| `tile.padding`, `tile.barHeight`, `tile.closeSize` | 12, 36, 14 | A tile's content and its title bar |
| `tile.sidebarWidth`, `tile.sidebarInset`, `tile.sidebarRadius` | 196, 8, 14 | A sidebar in a tile |
| `rail.radius`, `rail.padding`, `rail.gap`, `rail.dot` | 18, 8, 8, 4 | The rail, and a running app's dot |

Managr's built-in mods and its own windows take every colour, size, radius and font from the theme, so a theme changes all of them. The few numbers they keep are proportions of the rail's icon size, which is a setting, not a token (an app icon's shape, the Dock's gap between icons), each marked with a `// literal:` comment saying why (`managr check` warns about the rest, section 9, and Managr's tests fail on any in a built-in).

A complete theme, showing all three tiers:

```json
{
  // A cooler, bluer Managr.
  "description": "Slate greys and a teal accent.",
  "primitive": {
    "gray": { "50": "#eef1f4", "800": "#2f3a45", "900": "#1d252d" },
    "teal": { "500": "#14b8a6" },
    "font": { "family": ".SystemUIFont" },
    "type": { "body": { "size": 14, "weight": 400 } },
    "radius": { "md": 8 },
    "space": { "4": 8 }
  },
  "semantic": {
    "accent": "{teal.500}",
    "border": { "light": "#d0d7de", "dark": "{gray.800}" }
  },
  "component": {
    "row": { "height": 30, "radius": "{radius.md}" },
    "menu": { "width": 240 }
  }
}
```

### One mod's own look

A theme's `mods` block overrides tokens for one mod, by its name. Each mod's block may have `semantic` (roles, light and dark as usual), `component` (component tokens), and the scales `radius`, `space` and `type`, written as in `primitive`:

```json
{
  "mods": {
    "wifi": { "component": { "row": { "height": 32 } }, "semantic": { "accent": "{teal.600}" } },
    "rail": { "radius": { "lg": 0 } }
  }
}
```

- **What the mod gets.** `theme()` called from that mod is the theme with its overrides laid over it, object by object: what the block leaves out is the theme's (and what the theme leaves out, Managr's). Every other mod gets the theme as it is. `name` stays the theme's.
- **References** resolve against the theme's primitives, as everywhere: `{teal.600}` is the theme's teal (Managr's, unless the theme changes it). A mod's block can't add primitives. Its scales are literal numbers, and a scale step it changes moves that mod's tokens built on it: with `"radius": { "md": 0 }`, every token that is `{radius.md}` is 0 for that mod.
- **Which mod.** A mod is its own name wherever it's drawn: in the rail, embedded as a section, in a popover's card, in a tile. A section's `apps` mod gets `apps`'s overrides, not `rail`'s, though the rail holds it; a tile's `titlebar` gets `titlebar`'s. A copy of a built-in (Edit a Copy) has the built-in's name, so it gets the same overrides.
- **Checked like the rest.** An unknown key, a role or token that doesn't exist, or a reference to nothing makes the whole theme unusable, with `mods.<name>.…` in its `.error` (above). A mod that isn't installed is only a warning in `managr check <theme.json>`: a mod of yours may come later.

Managr's own theme has one: `setup`'s card is 348 wide (`"setup": { "component": { "card": { "width": 348 } } }`). A theme of yours that sets `card.width` leaves it so; give `setup` a block of its own to change it.

The overrides are for mods' `theme()`. Managr's own Rust-drawn windows and herdr's base components keep the theme's look, except the sizes Managr reads for a mod: a tile's title bar height is `titlebar`'s `tile.barHeight`, and Preferences' sidebar width is `managr-preferences`'s `tile.sidebarWidth`.

In a mod, read the tokens from `theme()`:

```js
const t = theme();
div().min_h(t.component.row.height).px(t.component.row.paddingX).rounded(t.component.row.radius)
  .text_size(t.type.body.size).text_color(t.fg).hover((s) => s.bg(t.hover));
```

## 6c. managr/ui: optional components

Managr ships the design's components (`docs/design/2026-12-23/components.md` §3), drawn from `theme()` tokens. They're optional: mix them with your own drawing, or draw everything yourself with the tokens (section 6b). Drawn by hand with the same elements and tokens, a mod must look the same as with them. Import them by name:

```js
import { View } from "gpui-kit";
import { card, section, row, toggle } from "managr/ui";

export default class Wifi extends View {
  init() { this.on = true; }
  render(cx) {
    return card({ title: "Home" },
      section(row("Signal", "-52 dBm"),
        row("Wi-Fi", null, { action: toggle(this.on, { id: "wifi", onChange: (on, cx) => { this.on = on; cx.notify(); } }) })));
  }
}
```

Each returns an element you can chain more on. Heights are minimums, line height is 1.25 times the text size, and each sets the theme's font. **Anything clickable needs an `id`** (a component given `onClick` without one throws, saying so); without `onClick` a row or button isn't clickable and has no hover or pressed state. A control's click doesn't also reach a clickable row around it.

- **`card(options, ...children)`**, or `card(...children)` (`null`, `undefined` and `false` children are left out, as in `section()`): a popover's body, `surface` with a `border` outline, `component.card` wide and padded, children `section.gap` apart. `title` (the thing itself, such as the network's name, not the mod's) in `headline`, `subtitle` in `footnote`, `muted`. In a tile, use the children without the card: the window has its own fill and padding. `bare: true` gives just that, the title and children `section.gap` apart without the box (also for a popover, which draws the box itself: section 8). `card({ title: "Home", subtitle: "Connected" }, section(…))`. When the host passes `popOut` in `props()` (the popover does, for a rail item that opens as a window: section 8), the title's line ends in the Open as Window button, by itself: the mod needn't know.
- **`popOutButton()`**, **`popsOut(name)`**, **`POP_OUT_ICON`**: the Open as Window slot. `popOutButton()` is the button `card()` draws (an `iconButton(POP_OUT_ICON)`, label "Open as Window"; a click opens the tile, or brings it forward, and closes the card), or `null` when the host didn't ask for one: a mod that draws its own title row instead of `card()`'s puts it at that row's end. `popsOut(name)` says whether a mod opens as a window from a rail card or menu (launchable, on, and not `"popOut": false`), for hosts. `POP_OUT_ICON` is `picture-in-picture-2` (section 6).
- **`section(options, ...rows)`**, or `section(...rows)`: rows in a `raised` group, a `border` line between each (never first or last), set in past the icon of the row above. `heading` above in `headline`, `note` below in `footnote`, `muted`, each `section.headingGap` away. `grow: true` makes the section take the height its column has left, its group growing with it (for charts in a tile; rows don't grow). `section({ heading: "Network", note: "From the router." }, row("IP", ip), row("Router", gw))`
- **`row(label, value, options)`**: every line in a card, list, menu or sidebar: the label (`body`, `fg`), then the value (`muted`, right-aligned), then `action`. Labels never truncate while there's a value: the label keeps its width and the value takes what's left, truncating first. A row without a value truncates its label only when the row is too narrow for it. Options: `subtitle` (a second line in `footnote`, `muted`; the row is `tallHeight`), `icon` (a Lucide name at `icon.size`, or an `iconTile()`), `action` (`button()`, `iconButton()`, `toggle()`, `badge()`, a chevron), `tag` (an element just after the label, such as a `badge()`), `muted` (the label in `muted`), `danger` (the subtitle in `danger`), `current` (`selected` behind it, no hover: a sidebar's chosen row), `disabled` (everything in `disabled`, not clickable), `id` and `onClick` (the whole row hovers in `hover`, presses in `selected`), and `tall`. A row is `row.height`, or `actionHeight` when its action is a `button()` or `toggle()`: those mark the element they return so the row can tell. For any other action as tall, pass `tall: true`. A row whose action is a `toggle()` toggles when any part of it is clicked (its id is the toggle's plus `-row`). To pick one of several in a group, lead with a `check` icon in `t.focus`, not `current`. `row("Local IP", ip, { action: iconButton("copy", { id: "copy-ip", label: "Copy", onClick: (e, cx) => cx.write_to_clipboard(ip) }) })`
- **`button(label, options)`**: `kind` `"quiet"` (default: `control`, hovered and pressed `controlHover`, text `fg`), `"primary"` (`accent`, `accentHover`, `onAccent`; one per view), `"destructive"` (`control`, `controlHover`, text `danger`) or `"link"` (no fill or side padding, `fg`). Text in `label`; `button.height`, `radius`, `paddingX`, `gap`. `large` (the last action in a card or form: `largeHeight`, `largeRadius`), `icon` after the label at `icon.smallSize` (`chevrons-up-down` opens a list of choices, `arrow-up-right` leaves Managr), `disabled` (fill `control`, a link none, text `disabled`). A destructive button acts on the second click: the first shows `confirm`, naming the act ("Remove Mod"; default the label and "?"), until it's clicked again or the pointer leaves. `button("Remove", { id: "rm", kind: "destructive", confirm: "Remove Mod", onClick: remove })` `guarded: true` is for a button that grants, resets or installs something: it works only once its window has been clear (`windowClear()`) for `GUARD_MS` (500 ms), and goes off again the moment it's covered or loses key status, so nothing can show you one thing and have you click another. Each guarded control also waits `GUARD_MS` from when it's first drawn with the window clear, so one that appears under the pointer (a confirm, a new step) doesn't work at once; call `rearmGuard()` when the page changes, so every guarded control waits again. Until then it's drawn as disabled and a click does nothing but start the wait over (clicking on and on never lands); the window is asked again at the click itself. A guarded destructive button's confirm waits too. Call `watchGuard(cx)` once from `init(props, cx)` (it checks every 100 ms and redraws as controls arm); without it guarded controls never work. Once the window has been covered for `HINT_MS` (2 s), a held control shows a quiet line under it naming the app over it (`windowCoveredBy()`): "Covered by Notes. Move it to use this." (`guardHint()` gives it). Moving or resizing the window starts every wait over. `guardArmed()` says whether the window has been clear long enough. In a check they're drawn armed. `toggle()` takes `guarded` too. Guarded in Preferences: Reset, the Agent Skill and command installs, Allow and Fix… for window access, Delete Helper, Move to Trash, the Hide the Dock switch and mods' on/off switches; in setup: Allow…, Open System Settings, Open Again and Finish.
- **`iconButton(icon, options)`**: an icon alone, for Copy and similar, inside a row: `icon.smallSize` in `muted`, in a `space["10"]` square at `radius.sm`; hovered `hover`, pressed `selected`, disabled `disabled`. `label` says what it does, for accessibility. A `copy` button shows `check` in `done` for 1.5 seconds after a click. `flush: true` lines the glyph's own edge up with the content edge (the values above it, a card's title line), letting its hover box reach past instead of indenting it: use it for an icon button at the end of a row or title line. `iconButton("copy", { id: "copy", label: "Copy", flush: true, onClick })`
- **`toggle(on, options)`**: a switch (`switch` is a reserved word). `onChange(on, cx)` gets the new value; `id`, `disabled`, `label`. On: track `accent`, knob `onAccent` at the end. Off: `input`, knob `onIcon` at the start. Disabled: `control`, knob `disabled`. `component.switch` sizes; no hover or pressed state. `toggle(this.on, { id: "dock", onChange: (on, cx) => { this.on = on; cx.notify(); } })`
- **`badge(count, options)`**: a count in `caption`, `onAlert`, on `alert` (`kind: "alert"`, the default: it wants you) or `quiet` (`kind: "quiet"`: it has news), or outlined in `warning` with no fill (`kind: "warning"`: a caution, never something that wants you). `count` may be a word instead (`"High risk"`). Over 99 reads `99+`; `true` is a dot (`badge.dot`); zero draws nothing (and a row leaves it out). `badge(3)`, `badge(true, { kind: "quiet" })`, `badge("High risk", { kind: "warning" })`
- **`iconTile(icon, color)`**: a glyph (`icon.tileGlyph`, `onIcon`) on a square (`icon.tileSize`, `tileRadius`) in `iconBlue`, `iconGreen`, `iconOrange`, `iconPurple`, `iconTeal` or `iconGray`: `color` is `"blue"`, `"green"`, `"orange"`, `"purple"`, `"teal"` or `"gray"` (default). For Preferences, onboarding and permission lists; leave it out of data cards. `row("Wi-Fi", null, { icon: iconTile("wifi", "blue") })`
- **`field(input, options)`**: a text field around an `InputState` from `gpui-base`, made in `init()`. `label` (always give one) above in `footnote`, `muted`; the box in `field` with an `input` outline, `component.field` sizes, text `body`, `fg`; `message` below in `footnote`, `dim`. Focused, the outline is `focus` at `focus.width`, and the padding gives up the difference so the text stays put. `error` (text) outlines it in `danger`, focused too, and replaces the message, in `danger`. `disabled` draws its text in `disabled` with a `border` outline, and it can't be edited. `field(this.name, { label: "Name", error: this.bad ? "A name can't contain a slash." : null })`
- **`state(options)`**: an empty or error state, a centred column: `icon` at `icon.largeSize` in `dim` (`danger` with `error: true`), `title` in `label`, `fg`, `hint` in `footnote`, `muted`, and `action`, a quiet `button()`, `space["4"]` below. If only part of a card is missing, keep the rest and explain in place. `state({ icon: "inbox", title: "Nothing wants you", hint: "Signals from your apps show up here." })`
- **`permission(name, options)`**: a `row()` with an `iconTile()` (`icon`, `color`), the reason (`why`, always shown) as its subtitle, and one of four endings by `state`: `"needed"` (an Allow button, primary with `primary: true`, calling `onAllow`), `"allowed"` (`check` and "Allowed" in `footnote`, `done`), `"later"` ("When needed" in `footnote`, `dim`), `"denied"` (Open Settings…, calling `onSettings`). `guarded: true` makes Allow a guarded button (see `button()`); `tag` is passed to its `row()`. Its buttons' ids are `id` (default `permission-` and the name, in lowercase with dashes) plus `-allow` or `-settings`. `permission("Calendars", { icon: "calendar", color: "orange", why: "Shows your next event", state: "needed", onAllow })`
- **`typeset(element, style)`**: sets an element's text in a type style (`t.type.body`, `t.type.headline`…): its size, weight and a line height 1.25 times the size. For text you draw yourself. `typeset(div(), t.type.footnote).text_color(t.muted).child("Last 60 seconds")`
- **`choice(picture, options)`**: one of two or three pictures to pick from (the rail's edge, the Dock); the whole tile is clickable and tiles side by side share the width. `picture` is an element, or a function given the colour to draw its mark in (`dim`, or `accent` when chosen). The picture is `field` at `radius.sm`, 36 high, or 68 with a `subtitle`, outlined in `input`, or `focus` at `focus.width` when `chosen`. `label` in `body`, `muted` (`fg` with a subtitle, `fg` and bold when chosen), `subtitle` (what picking it does) in `footnote`, `muted`. Hovered, the tile fills with `hover`. Only the chosen one is marked. `choice((mark) => div().absolute().left(t.space["2"]).top(t.space["2"]).bottom(t.space["2"]).w(t.space["3"]).bg(mark), { id: "left", label: "Left", chosen: edge === "left", onClick })`

**Focus.** Buttons, icon buttons, toggles and choices are gpui-base `Button`s, so Tab reaches them and Space or Return presses them. While one has focus it has a ring in `focus`, `focus.width` thick and `focus.gap` outside it, its radius the control's plus both (0 stays 0), laid over so nothing moves. GPUI gives a mod focus styles but not keyboard-only ones, so the ring also shows after a click, until focus moves on. Rows aren't focusable.

How it reaches your mod: when one of your mod's `.js` files imports `"managr/ui"`, Managr writes its own copy to `managr/ui.js` in your mod's folder (when the mod loads, when it reloads, and in `managr check`) and rewrites it whenever it differs, so your mod always gets the copy that matches the Managr it runs in. Don't edit that folder, and leave it out of version control; saving it doesn't reload the mod. Managr's built-in mods get the copy too: the app's from the build, and the repo's own `mods/` when a build run from the repo loads them (after a built-in starts importing it, relaunch, as its live reload doesn't write the copy). Managr writes it only into mods directly in your mods folder (and those built-ins), never through a link: a linked mod folder, or a linked `managr/` in it, gets no copy, so the import fails there. `managr check` on a folder elsewhere checks a scratch copy and leaves the folder alone.

## 7. Rules that bite

- **The clipboard:** built-in mods may write it (`cx.write_to_clipboard(text)`); a mod you add may too once it declares `clipboard` with a `why` (section 2b), else the call throws. Managr reads the capability each time the mod loads, and a reload after an edit keeps the old answer, so after adding or removing it, close and reopen the mod (or relaunch Managr). No mod can read the clipboard (`cx.read_from_clipboard()` throws).
- **`line_height` is a multiplier.** `.line_height(1.1)`, not `.line_height(14)`; 14 means fourteen times the font size.
- **No browser APIs.** There's no `document`, no `fetch` you can count on, and no DOM events. `localStorage` exists and survives restarts (values are strings: `JSON.stringify` objects). For anything on the Mac, use `appleScript()` or the `managr` calls.
- **Times from `events()` are in seconds,** while JavaScript `Date` uses milliseconds: `new Date(e.start * 1000)`.
- **Don't do work in `render`.** No `appleScript`, no `spawn`, no timers there. One exception: kicking off a fetch when something it depends on changed, guarded so it happens once (see how the Window mod takes a new picture only when `props().window` changes).
- **AppleScript launches apps** if you `tell` one that isn't running. Check first: `if application "Music" is not running then return "stopped"`.
- **Clicks without an `.id()` do nothing.**
- **A thrown error in `render`** shows the error in place of your mod. Wrap anything uncertain and keep the last good state.

## 8. Hosts Managr ships

Managr's own hosts are mods written with the same `managr` module as yours, as case studies of what a host does: `rail` and `popover` in the built-in mods folder (`Managr.app/Contents/Resources/mods/`), each with `"host": true` (always on), and the tile window Managr itself opens. Each gives its children places, and `props()` says which (below).

| Place | Host | What it is |
| --- | --- | --- |
| `rail` | the rail | In place of an app's icon (routed, below), or a rail item |
| `section` | the rail | A section of the rail, along it (section 8a) |
| `popover` | the popover | The card that opens when you hover an app in the rail, or a rail item |
| `tile` | Managr's window | A window of its own, among your other windows |
| `surface` | Managr (the rail), or the mod that opened it | A pop-up over other windows (`openSurface()`, section 4a) |
| `embedded`, or what the host passes | any mod | Inside another mod (section 8b) |

Beside the hosts, the `windows` mod is a service (`"service": true`) that draws nothing; its one setting, the apps pinned to the rail (`pinned`), is superseded by the rail's `sections` (section 8a) and read only while those aren't set. Windows come from `windows()`, Managr's own reader; spaces only from a provider (section 6a).

### The rail

A thin bar on any edge of the screen, made of **sections** (section 8a), each a mod embedded in the rail: your apps (Dock-style, running dots and badges), items such as Trash and Preferences, and any mod you place there. It gives mods four places:

- **App icons, through `routes`:** a mod in place of an app's icon (`place: "rail"`). Routes, below.
- **Sections:** a mod placed along the rail (`place: "section"`), section 8a.
- **Items:** small mods that don't belong to an app (`place: "rail"`, no `app`), below.
- **The cards items open:** an item's card, drawn by the popover (`place: "popover"`), below.

### Routes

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
- A mod switched off (`"enabled": false` in its block, or its switch in Preferences) is skipped; the app falls through to the next route. Switched off, a mod doesn't load embedded either (`modEnabled()`).
- A mod can ask which mod the routes give an app with `route(bundle, place)` (section 4a), as the rail and popover do.

### Rail items

Some mods don't belong to an app: Trash, Preferences. They're placed in an items section of the rail (section 8a), `{ "items": ["trash", "preferences"] }`; that's the default rail's last section. An item is drawn in the rail like a mod in place of an app's icon (`props()` has `place: "rail"`, no `app`) and may handle its own clicks (call `cx.stop_propagation()`); otherwise a click opens its card at once. Hovering it shows its card (`place: "popover"`), or just its title when its `mod.json` says `"card": false`. An item appears once, in the first items section that lists it. The built-in `wifi` mod is a worked example (`Managr.app/Contents/Resources/mods/wifi/`): one view that draws a rail item (signal bars), its card and, with `"launch": true`, a tile, branching on `props().place`; it declares `network` (`wifiInfo()`, `networkRates()`), `location` (`wifiName()`) and `publicIP` (`publicIP()`, asked only when the card's Show is clicked, kept in memory until Hide or the network changes) with a `why` each, keeps a rate history shared between its copies with `share()`, and keeps its pure logic in `wifi.js`. While the `rail` block has no `sections`, the items are the superseded `rail.items`: to add one, write the default rail out as `sections` first (section 8a, as the rail's Add Section does, keeping the pinned apps and `size` from `pinned_size`), then add it; or ask the person to add it in Preferences › Mods.

### The popover

A card that opens beside the rail, itself a pop-up surface the rail opens. It hosts two places, both `place: "popover"`:

- **An app's card,** through the `popover` block's `routes` (above), with `app` and `name` in `props()`, and `window` when it's about one of its windows. Routed to `"none"`, it lists the app's windows and tabs; the default routes end with `"*"` → `window`, the window preview.
- **An item's card:** the item's own mod, without `app`.

The popover draws the card's box (`card()`'s: `surface`, outlined, `component.card` wide and padded) and, for an app, its title: the app's name, clickable, with how many windows or tabs under it. An item's mod draws its own title, the thing itself (the network's name, not "Wi-Fi"): `card({ title, subtitle, bare: true }, …)` gives the title and children without a second box.

**Open as Window.** When an item's mod is launchable and switched on (Wi-Fi), the popover passes `popOut` (the mod's name) in its `props()`, and `card()` ends the title's line with an Open as Window button (`picture-in-picture-2`): a click opens the mod's tile, or brings it forward, and closes the card. The item's right-click menu offers Open as Window too, first. A mod that draws its own title row, not `card()`'s, places `popOutButton()` at its end (section 6c). `"popOut": false` in `mod.json` leaves both out. App cards never get it.

The window preview (`window`, popovers' default content) has `"fixed": true`: part of Managr, always on. Its `preview` setting (`"window": { "preview": false }`) turns the picture off, leaving the window list. A card's mod whose `surface` asks for a box gets one (section 6a), with its radius and edge but no shadow: the design's one shadow is the rail's.

### Managr's window: tiles

A mod with `"launch": true` opens as a tile, a window of its own among your other windows. Tiles don't need a route. The built-in `wifi` mod is the example: its view draws a rail item, its card and, with `props().place` `"tile"`, its tile.

While a launchable mod is switched on, Managr makes it an app of its own, `~/Applications/Managr/<title>.app`, with the mod's `icon` drawn as its icon: Spotlight, Raycast, Launchpad and Finder find it, and ⌘-Tab and the Dock show its name and icon while its tile is open. Opening the app opens the tile, or brings it forward, starting Managr first if it isn't running. Managr keeps the folder in step: the app goes (to the Trash) when the mod is switched off, removed or loses `launch`, it's made again when the title or icon changes, and it's brought up to date when Managr is. Managr only touches apps it made there. Preferences is launchable too, but has its own place (Managr's menu bar item) and no app there.

Other ways to open one: Managr's menu bar item (Open Wi-Fi), `openTile(name)` from a mod, `managr open <name>` in a terminal, and the link `managr://open/<name>` (for Shortcuts, Raycast and the like). The link does that and nothing else: any page or app can send it, so it takes no other verb and passes nothing to the mod, and a name that isn't a launchable mod that's on is refused, with a line in Managr's log.

The app's bundle id is `dev.irrg.managr.tile.<name>` (characters other than letters, digits and `-` become `-`). Keep that id in a rail section, as any app's (`{ "apps": ["dev.irrg.managr.tile.wifi"] }`, or Keep in Rail from its right-click menu while it's open, or Preferences › Mods › Keep in Rail), and the rail shows the mod's icon, a running dot while its tile is open, and opens or brings it forward on a click.

A new tile opens at its `mod.json`'s `tile` size (no bigger than the main screen's visible part, less a margin), or else fits what the mod draws: as wide as your content is drawn (at most 468; draw it a set width, such as `component.card.width`, while `props().height` is 0) and as tall. That width is also the narrowest the window can be made. After that it's whatever size the window is resized to: fill it (`size_full()`), and give the extra height to what can use it, such as charts (`section({ grow: true }, …)`), not rows. The built-in `wifi` mod opens a card wide and, from 560 wide, puts its sections in two equal columns, its charts exactly as tall as the details beside them (out of the flow: `relative()` around `absolute().inset_0()`), so they never make the window taller. Every tile starts with the built-in `titlebar` mod, the design's title bar (`component.tile.barHeight` high, the close button on the left, the mod's icon and title in the middle, dimmed while the window is in the background); so draw your tile's content below it, padded by `component.tile.padding` at the sides and bottom and nothing on top. A stack (`"stack"`) draws its mods top to bottom in one tile and names its own, `titlebar` first for a strip to drag it by; in a tile, `closeWindow()` and `moveWindow()` act on its window.

### `props()` in each place

| `place` | `size` | `width` × `height` | Extra fields |
| --- | --- | --- | --- |
| `rail` | `"icon"` | The icon's box, 40 × 40 at the standard icon size (the user can make it 32 to 64) | `icon` (the app icon's shape, below); `app` (bundle id), `name` (app name), none for rail items |
| `section` | none | `width` is the rail's thickness across (62 at the standard icon size); along it, `length` (points, or `null`: as long as you draw) | `icon` (the small icons' size, a number), `side`, `small` (`"row"` or `"wrap"`), `frame` (the rail's window) and `rail` (the rail) on screen, plus the section's own `props` |
| `popover` | `"card"` | The card's width less its padding (`component.card.width` − 2 × `paddingX`: 252 with Managr's theme) × 0. **0 height means: take the height your content needs.** | `app`, `name` when it's about an app; `window` (`{ id, title, … }`) when it's about one of its windows; `popOut` (the mod's name) on a rail item's card that opens as a window (`card()` draws its button) |
| `surface` | `"card"` | The window's size, as the mod sets it (`setFrame`) | `surface` (its id) and whatever its opener passed |
| `tile` | `"card"` (or `"titlebar"` for the title bar mod) | While the tile first opens: 468 × 0, and the window fits your content's own size (at most 468 wide). After that: the window's real size (below the title bar). | `title` (the tile's title), `icon` (its mod's icon) |
| `embedded` (when the host passes no `place`) | what the host passes | what the host passes; the element is as big as the mod draws | whatever the host passes (section 8b) |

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

## 8a. The rail's sections

The rail is a list of sections, in order (top down on a side, left to right on the bottom), with a line between each two. Each section is a mod embedded in the rail, and scrolls on its own. They're the `sections` setting in the `rail` block:

```json
{
  "rail": {
    "sections": [
      { "apps": ["com.apple.iCal", "com.apple.finder"], "name": "Everyday", "size": 160 },
      { "apps": ["com.adobe.*"], "running": true, "name": "Work" },
      { "mod": "pomodoro", "props": { "minutes": 50 } },
      { "items": ["trash", "preferences"] }
    ]
  }
}
```

An entry takes one of three forms:

| Form | What it is |
| --- | --- |
| `{ "apps": [...], "running"?, "name"?, "size"? }` | Kept apps: the `apps` mod showing this list, in order. A bundle id shows whether the app runs or not (with a running dot when it does); a pattern (`com.adobe.*`, as in routes) shows every running app it matches. `"running": true` also takes in every running app with a window that no section keeps, after a line inside the section. Only one section may have it: the first does, the rest show their own apps only (the log and Preferences say so). |
| `{ "items": [...], "name"?, "size"? }` | Small item mods, such as `trash` and `preferences` (section 8). |
| `{ "mod": "<name>", "props"?: {...}, "name"?, "size"? }` | Any mod, embedded with these props. This is the general form; the other two are short for it (`{ "mod": "apps", "props": { "apps": [...], "running": true } }`). |

The rules:

- **An app shows once,** in the first section that keeps it (the kept lists in order, then the running section's running apps). An exact id later in the same list places the app rather than a pattern before it.
- **Length along the rail:** apps and items sections fit what they hold, up to `size` (points). A mod section is its mod's `length` (section 2), unless `size` overrides it, and otherwise as long as it draws. The running section takes what's left. Drag the line after a section's kept apps to size them (saved as that section's `size`).
- **Dragging an app** reorders it within its section's list, and across a line into another apps section's list. Into the running apps, it leaves its list; out past the rail's inner edge, it leaves its list. An app a pattern keeps stays where the pattern puts it.
- **Keep in Rail and Remove from Rail,** in an app's menu, act on its section: Keep adds a running app to the running section's list; Remove takes it out of its section's list (still running, it shows among the running apps until it quits). An app kept by a pattern offers neither: edit the pattern.
- **A switched-off mod** has no section, and its line goes with it.
- `name` labels a section; the rail doesn't show it yet.
- **Right-click the rail outside its apps** (a line, a section's empty space, an item) for its section menu, in the same pop-up as an app's menu. **Add Section** puts an empty `{ "apps": [] }` after the section you clicked (after the one before a line you clicked), but never after an items section: clicked there, it goes before it. **Remove Section** shows when you clicked inside an apps section that isn't the running one, and isn't the only section left: its entry goes, so its kept apps leave the rail's lists, and running ones show among the running apps (as Remove from Rail). Neither touches the entries it doesn't add or remove. When `sections` is set but isn't a list, the menu doesn't open: fix it by hand.
- **An empty apps section** (nothing to show, and not the running section) shows a drop zone an icon long, outlined faintly. Drag an app onto it to keep it there; once it holds an app, the outline goes.

Without `sections` (or with an empty list), the rail is built from the settings before them: `[{ "apps": <windows.pinned>, "running": true, "size": <rail.pinned_size> }, { "items": <rail.items> }]`, and while a spaces provider is on, its mod between the two. Those three settings are superseded: once `sections` is set, they're no longer read, and Keep, Remove and dragging write `sections` instead of `windows.pinned`. The rail's own Add Section and Remove Section write that default out as `sections` first (as shown, `size` from `pinned_size`), then make their change; the three old settings are left as they were.

A section mod gets `place: "section"` in `props()` (section 8, "`props()` in each place"), with its section's `props` beside Managr's own (Managr's win where both name a key). Writing to `sections` from a mod needs `"rail"` in its `writes`.

## 8b. Writing your own host

Any mod can be a host: embed other mods in it and decide their places, sizes and props, as the rail embeds its sections, the apps section embeds the mods routed in place of app icons, and the popover embeds a card's mod. Hosts still to come (a switcher, say) are just more of these.

```js
import { Mod } from "managr-ui";

div().w(40).h(40).child(Mod("calendar", "cal", JSON.stringify({ place: "rail", size: "icon", width: 40, height: 40 })))
```

- **`Mod(name, key, props)`:** draws mod `name` inline, in the same window, sized like any element (it's as big as it draws; size the element around it). `key` keeps it apart from other copies in the same window: the same key keeps its state while your mod redraws. `props` is a JSON string; the embedded mod reads it as `props()` (with `place: "embedded"` if you pass no `place`), and changed props reach it on the next frame.
- **The props to pass:** to draw a mod as one of Managr's hosts would, pass what that place gives (section 8, "`props()` in each place"): at least `place`, `size`, `width` and `height`, and the extra fields its mod reads (`icon` for `rail`, `app` and `name` for an app's card). Anything else you pass reaches it too.
- **Its length:** a mod's `length` from its `mod.json` is `modLength(name)` (points at the standard icon size, or `null`); scale it with your icon size, as the rail does for sections (section 2).
- **Which mod:** to place mods by app as the rail and popover do, keep a `routes` setting and resolve it, or ask Managr's own routes with `route(bundle, place)` (section 4a).
- **It loads the frame after it first appears,** not while your mod draws, so it's blank for a frame.
- **A mod is never trusted beyond its host.** Inside a host you add, a built-in mod runs without Managr's permissions and without its own capabilities: its calls that need one are refused, and it writes no settings. Preferences, `setup` and herdr's own mods (`herdr:…`) aren't drawn in a host of yours at all. The same goes for a surface your mod opens with `openSurface()` (whose `key` is your mod's own: it never replaces one of Managr's, such as `popover`) and a `stack` of yours. A mod you add keeps its own capabilities wherever it's drawn.
- **A switched-off mod doesn't load:** `Mod()` draws nothing for it, and a copy loaded before unloads within a second, its timers stopped and the values it shared cleared. Leave its place out too (`modEnabled(name)`), as the rail does.
- **It's its own box** (section 6a): you place it; it draws inside. It gets only its own `capabilities`.
- **A pop-up instead:** `openSurface(mod, { frame, props, key, fit })` (section 4a) opens a mod in a window of its own over the others, as the rail opens popovers and menus; its `props()` gets `place: "surface"` and what you pass.

The rail's source is the worked example, in the built-in mods folder (`Managr.app/Contents/Resources/mods/`): `rail/main.js` embeds its sections with `Mod()` (with `rail.js` resolving `sections` and lengths), `apps/main.js` puts routed mods in place of app icons and opens the popover with `openSurface()`, and `popover/main.js` embeds a card's mod. Read them; don't edit them.

### Coming: talking to your host

These aren't built yet. They're listed so mods written today fit them:

- **`emit(name, payload)`:** a child asks its host for something (open, close, more room); the host decides.
- **`store`:** shared state by key (the current space, the agent list), read and subscribed to, instead of every mod polling for it. Until then, `shared()` and `share()` (section 4a) hold values by key, each mod writing under its own name, without subscriptions.
- **`slot(name)`:** a host mod placing children by name, the way routes place mods in the rail and popovers. Until then, a host embeds others with `Mod()`, above.

Until then, keep a mod self-contained: everything it shows comes from its own state, `props()`, `theme()` and the `managr` calls.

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

### Checking a mod, and the agent loop

After every change, check the mod:

```sh
managr check ~/.config/managr/mods/<name>
```

`managr` is Managr's program. If `command -v managr` finds nothing, use the full path, `/Applications/Managr.app/Contents/MacOS/managr`; Preferences › Write Mods with AI puts `managr` on your PATH (a link in `~/.local/bin`) when you ask it to.

It checks `mod.json` by the rules Managr reads it with (known fields only, so a typo is named; types; a Lucide icon Managr ships; capabilities Managr knows, each with a `why`), warns about colours, sizes, radii and fonts your scripts write themselves instead of reading `theme()` (a number in a style method such as `.px(12)` or `.text_size(size * 0.28)`, a sized preset such as `.text_sm()`, `.rounded_md()` or `.shadow_lg()`, a font named in `.font_family("…")`, a quoted hex colour; 0, and 1 or 2 multiplying or dividing, are fine; a literal you mean says why in a comment with `literal:` and a reason, on its line or the one before), then loads the mod on Managr's runtime and renders it once in a hidden window, without Managr running. It exits 0 with `check passed`, or 1 with each error as file, line and message. A launchable mod is checked as a tile, one with a `length` as a rail section, others as a popover card; `--place rail|section|popover|tile|surface` picks another place, and `--props '<json>'` adds props (the popover host needs `--props '{"name": "Music"}'`).

A check keeps the mod from the world: `checking()` is true, every call that acts (scripts, windows, surfaces, settings, requests) does nothing and prints a warning, reads of Managr's state answer as a fresh Managr's (settings are the defaults, nothing is shared), storage is a throwaway file, and nothing asks macOS for a permission. A check that hasn't finished in 20 seconds fails. It renders only the first frame unless you add `--wait <ms>` (below); clicks don't run, so a passing check isn't the same as having seen the mod on screen.

A host's embedded mods (`Mod()`, section 8b) are drawn too once the check draws again (`--wait` or `--shot`), each kept from the world as the host is: the same stand-ins and samples, a throwaway store, no settings read, and every mod on, whatever Preferences says. `route()` answers as a fresh Managr's routes would. They're built-ins only, unless the mod you check is in your mods folder: then yours are found as Managr finds them. herdr's own mods aren't drawn. The output lists each as `embedded <name> (<key>):` with what it describes, and one that fails to load or throws fails the check. A popover checked with `--props '{"name": "Music"}'` is Music's, a sampled app (the rail opens it with the app's bundle id), so it shows the music card.

Facts with samples: during a check, `apps()`, `windows()`, `wifiInfo()`, `networkRates()` and `events()` answer with small fixed sample values instead of this Mac's: three apps (Finder, Safari, Music), two windows, a Wi-Fi link on documentation addresses (`192.0.2.x`, no network name), steady traffic rates, and an all-day event plus two meetings in the next few hours (those overlapping the range asked for). Every object is marked `sample: true`. A fact that needs a capability is refused without it, as in Managr. Other facts answer as a fresh Managr would (settings are the defaults) or are left as they are (`screens()`, `theme()`, `props()`…); `wifiName()`, `publicIP()`, `tabs()`, `windowImage()` and the rest do nothing and answer null. So in a check, do read (once, without a timer) rather than skipping reads with `checking()`.

For a mod whose data arrives asynchronously, add `--wait <ms>` (at most 5000):

```sh
managr check ~/.config/managr/mods/<name> --wait 1000
```

The check then loads the mod again, draws it, lets it run that long (its `cx.spawn` reads settle, with the samples above), draws it again, and fails if the view throws then. It prints what the view describes at that point (each element, its styles and its text), so you can see the card filled in before Managr runs it.

In the running app, a mod in your mods folder that fails to load or throws while drawing gets `<name>.error` in the mods folder, saying why; it goes once the mod loads cleanly.

Under another theme: `--theme loud` (or one of yours by name, or a theme file's path) checks the mod under that theme instead of Managr's own, and fails if the theme can't be used; `--appearance light` draws the light side (dark by default). Under `loud`, anything that still looks like Managr isn't reading a token. To see what the check drew, `--shot <file.png>` saves a picture of it after the wait (drawn by GPUI, as `managr shot` does, so no permission), in a window `--size <w>x<h>` points (default 320x240). A tile (`--place tile`) given `--size` is drawn on the window's fill and gets that size in its props, as a tile that has opened does; without `--size` it gets 468 × 0, as a tile that's opening:

```sh
managr check ~/.config/managr/mods/<name> --wait 500 --theme loud --appearance light --shot /tmp/check.png --size 600x800
```

`managr check <file>.json` checks a theme instead (section 6b): unknown keys, bad colours and references to nothing, each with where it is (`semantic.fg.dark: …`, `mods.wifi: semantic.accent: …`), and warns about a `mods` block for a mod that isn't installed. It exits 0 with `check passed` when Managr would use the theme.

To see it in the running app:

```sh
managr shot /tmp/managr-shot.png
```

It saves a PNG of what Managr draws, the rail and any open popover or menu laid out as on screen, and prints the file's absolute path (by default `managr-shot.png` in the current folder). `--mod <name>` takes only that mod's window. Managr draws its own windows again into the picture rather than reading the screen, so it needs no Screen Recording permission and never shows other apps. Managr must be running, and pictures must be on: they're off until you turn on "Let agents take pictures" in Preferences › Write Mods with AI, or install the Agent Skill or the `managr` command there (either turns it on; it's `allowShots` in the `managr` block of settings.json, which no mod can write). Off, `managr shot` refuses and says where to turn it on. Managr logs every picture it gives, with the app the command ran in. A check's `--shot` draws in the check's own process and works either way. A tile is an app of its own, so it isn't in the full picture, but `--mod <name>` takes an open tile of that mod: Managr asks the tile, which draws its own window the same way and answers only Managr. What the tile shows (a calendar's events, a network's name) is in the picture, as it is for Managr's own windows.

So the loop, for a person or a coding agent: edit, `managr check` (with `--wait 1000` when the mod reads anything asynchronously), fix until it passes, then look for `<name>.error` once Managr has picked the change up, and look at it with `managr shot`. `managr --skill` prints this loop as an Agent Skill for coding agents; Preferences › Write Mods with AI installs the `managr` skill for Claude Code, which points there, and starts a mod for an agent to write.

To try a mod: save it into your mods folder, then route an app to it (`routes` in the `rail` or `popover` block, in Preferences › Mods), add it to an items section (section 8), place it as a rail section (section 8a), or set `"launch": true` and open it as a tile. Managr's log is at `/tmp/managr.log` when it's started with `open --stdout /tmp/managr.log --stderr /tmp/managr.log /Applications/Managr.app`; load errors appear there and in place of the mod.

## 10. A complete example

A countdown mod. In the rail, a timer glyph in an app icon's shape, bright while it runs; in a popover, the time left with Start, Pause and Reset; as a tile, a large clock.

`pomodoro/mod.json`:

```json
{
  "spec": "0.6",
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
      .hover((s) => s.bg(t.hover))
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
      // An app icon's shape (section 8, "Drawing as an app icon").
      const { size, radius } = p.icon ?? { size: 32, radius: 7 };
      const k = size / 32;
      return h_flex()
        .w(p.width)
        .h(p.height)
        .justify_center()
        .items_center()
        .child(
          h_flex()
            .size(size)
            .rounded(radius)
            .bg(t.tile)
            .justify_center()
            .items_center()
            .child(svg("icons/timer.svg").size(Math.round(16 * k)).text_color(running ? t.fg : t.muted)),
        );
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

To use it: copy the folder into `~/.config/managr/mods/pomodoro/`, then add it to an items section of the rail (section 8) or place it as a section (section 8a), in Preferences › Mods, or open it from Managr's menu bar item.

## 11. Checklist before you're done

- `managr check <folder>` passes (section 9), and there's no `<name>.error` in your mods folder. Once it's placed, `managr shot` shows it as you meant.
- `mod.json` has `spec` (`"0.6"`), `title` and `icon`; the folder name is lowercase with dashes.
- `main.js` default-exports a class extending `View`, with state set in `init`.
- Every color comes from `theme()`; every size fits `props()`.
- Anything a user might want different is a setting with a default, read through `settings()`.
- Every clickable element has a unique `.id()` and a hover state.
- Async work runs in `cx.spawn` and ends with `cx.notify()`; nothing async in `render`.
- The rail version draws in `props().icon`'s shape on a background that works in light and dark, and click handlers there stop propagation.
- Empty and error states say what to do, in sentence case.
- Pure logic sits in its own file, with a Node test if it's in Managr's repo.

## Changes

| Version | Changes |
| --- | --- |
| 0.6 | Spaces providers (section 6a): `provides` in `mod.json`, `provider()`, `request()` and `nextRequest()`, the provider's `spaces` list in `spaces.current`, and `needs` on settings. Breaks mods that call `spaces()`, `switchSpace()`, `moveWindowToSpace()`, `focusWindow()`, `managed()` or `setManaged()`: they're the built-in spaces provider's now; ask with `request("spaces", …)` and read `spaces.current`. Only the provider may share `spaces.*` keys. Later in 0.6, removed with the built-in spaces mod and the embedded window engine (0.1 ships without spaces): `lastSpaces()`, `setGaps()`, `windowEngineStatus()`, the built-in provider's engine calls (`spaces()`, `switchSpace()`, `moveWindowToSpace()`, `focusWindow()`, `managed()`, `setManaged()`), and the `windows` mod's `spaces` and `all_spaces` settings. Later in 0.6, adds only: the rail's `sections` (section 8a), which supersede `windows.pinned`, `rail.items` and `rail.pinned_size`; the `section` place; `length` in `mod.json` and `modLength()`; embedding documented (section 8b). The rail's `small_icons` loses `"storeys"` (it lies in a row). Later in 0.6, the rail's `wide` setting is gone (it's ignored if set), and with it the `wide` prop sections got; a mod that read it sees what it saw when the rail wasn't wide. Later in 0.6, adds only: `checking()` and `managr check` (section 9). Later in 0.6, adds only: the rail's section menu (Add Section, Remove Section) and empty sections' drop zones (section 8a); a kept apps section's `props()` has `running`. Later in 0.6, adds only: `managr shot` (section 9). Later in 0.6, docs: reorganised around mods and hosts; no API change. Later in 0.6, adds only: `publicIP()` and the `publicIP` capability, which Preferences shows as sensitive. Later in 0.6, adds only: themes (section 6b); `theme()` keeps every field it had, with the same values, and adds roles (`surface`, `raised`, `hover`, `selected`, `input`, `accent`, `onAccent`, `solid`, `onSolid`, `selection`, `working`, `blocked`, `done`, `idle`), `name`, `font`, `type`, `radius`, `space` and `component`; `managr check <theme.json>`. Later in 0.6, adds only: `zoneTime()`; `networkRates()` keeps a reading per copy of a mod. Later in 0.6, adds only: `managr/ui` (section 6c), early. Later in 0.6, adds only: the `clipboard` capability, which lets a mod you add write the clipboard. Later in 0.6, `managr shot --mod <name>` takes an open tile of that mod. Later in 0.6, `managr check --wait <ms>`; in a check, `apps()`, `windows()`, `wifiInfo()`, `networkRates()` and `events()` answer with samples marked `sample: true` (before: null, or this Mac's apps and windows), and are refused without their capability. Later in 0.6, Managr's theme is the design of 2026-12-23 (decision 0037 in Managr's repo): `theme()` keeps every field, with new values (`raised` is solid, `hover` a wash, `accent` a deeper blue, `column` the same as `surface`), and adds the roles `field`, `disabled`, `focus`, `control`, `controlHover`, `accentHover`, `danger`, `warning`, `chartA`, `chartB`, `iconBlue`, `iconGreen`, `iconOrange`, `iconPurple`, `iconTeal`, `iconGray` and `onIcon`, the tokens of `line`, `focus`, `icon`, `switch`, `field`, `badge` and `rail` and more of `row`, `button`, `section` and `tile`, `radius` `4xl` and `full`, and `space` `10`; `label` and `caption` change weight and `title` is 15; the built-in theme `loud`. Later in 0.6, `managr/ui` is the design's whole set (section 6c), no longer early: `card`, `section`, `row`, `button`, `iconButton`, `toggle`, `badge`, `iconTile`, `field`, `state`, `permission` and `choice`. `row(label, value)` hovers only when it's clickable (`id` and `onClick`), and `card()` has an outline; `managr check` takes `--theme`, `--appearance`, `--shot` and `--size` (section 9). Later in 0.6, the built-in mods take every colour, size, radius and font from the theme (MAN-26): the rail's corners default to `component.rail.radius` and the popover's to `component.card.radius` (your `surface.radius` still wins); a popover is `component.card.width` wide and its mods get that less its padding (252, was 276); an item's mod draws its card's title itself; a card's mod with a `surface` gets no shadow; every tile that isn't a stack starts with the `titlebar` mod, and tiles' props have `icon`; `managr/ui` adds `typeset()` and `card({ bare: true })`. Later in 0.6, adds only: a theme's `mods` block (section 6b, "One mod's own look"): `theme()` called from a mod includes that mod's overrides. Later in 0.6, adds only: `windowAccess()`, `setupState()`, `openSetup()` and `openPreferences(page)`; Preferences' `permissions()` can say `"partial"` for window access, whose title is now "Window access". Later in 0.6, adds only: `description` in `mod.json`, and a setting's `needs` may name another of its mod's settings (section 2a); Preferences draws a mod's settings as controls on its own page. Later in 0.6, `managr check --wait` and `--shot` draw a host's embedded `Mod()`s, inert as the host is, and `route()` answers with the default routes in a check (was null) (section 9). Later in 0.6 (MAN-35): `row()` never truncates its label while it has a value (the value truncates first); `section()` takes `grow`; a new tile fits its content's own width (at most 468, was always 468) and keeps it as its narrowest; the `titlebar` mod fills its tile's width; `managr check --place tile --size` gives the tile that size. Later in 0.6, adds only (MAN-38): Open as Window on a launchable rail item's card and right-click menu (section 8); `popOut` in `mod.json`; `tiles()` entries have `popOut`, and in a check list every launchable mod; `managr/ui` adds `popOutButton()`, `popsOut()` and `POP_OUT_ICON`, and `card()` draws the button when its host passes `props().popOut`. Later in 0.6 (MAN-36): breaks mods you add that call `windows()`, `dockBadges()`, `signals()`, `openSignal()`, `dismissSignal()`, `agents()`, `focusPane()`, `hideApp()`, `quitApp()` or `closeTile()`, read another mod's `shared()` key, or write a block of Managr's own with `setSetting()`, without declaring `windows`, `badges`, `signals`, `agents`, `controlApps`, `shared` or `managrSettings` (section 2b); `managr check` refuses them undeclared for every mod; `closeTile()` closes only tiles. Later in 0.6 (MAN-37): a built-in mod drawn inside a mod you add (`Mod()`, a surface it opened, a stack of yours) runs without Managr's permissions or its own capabilities, and Preferences, `setup` and `herdr:` mods aren't drawn there (section 8b); a surface key from a mod you add is its own. Later in 0.6 (MAN-39): breaks mods you add that call `raiseWindow()` without `windows`, `activateApp()` without `controlApps`, or `settings(block)` for another mod of yours without `shared`; `quit()`, `openSetup()`, quitting or hiding Managr and AppleScript to Managr are only Managr's own mods'; `closeWindow()`, `moveWindow()`, `setFrame()`, `setVisible()` and `ignoreMouse()` from a mod you add embedded with `Mod()` are refused, and `closeSurface()` of a surface it didn't open; `openSetup()` throws for an unknown step and `openTile()` for a mod that's off (or, from a mod you add, not in `tiles()`); `managr check` refuses `quit()` and `openSetup()`. Also breaks a mod you add that reads a companion's settings it lists in `writes` (it needs `shared` now) or opens a non-launchable mod or Preferences with `openTile()` (use `openPreferences()`); its surface keys are its own, apart from other mods of yours. Later in 0.6 (MAN-40): breaks mods that `share()` a key outside their own name (`<name>` or `<name>.…`); the rail's keys (`rail.frame`, `lit`, `app-drag`, `app-drop`) are only Managr's own mods' (your copy of `apps` keeps `app-drag` and `app-drop`), a built-in drawn inside a mod you add shares nothing (dropped), a dotted mod name owns no keys, and `managr check` refuses them; `shared()` without `shared` reads keys under the mod's own name (before: the keys it shared last itself). Later in 0.6, adds only (MAN-41): `windowClear()`; `managr/ui`'s `guarded` buttons and switches, `watchGuard()`, `rearmGuard()`, `guardArmed()` and `GUARD_MS`; Managr's own approval windows (Preferences while it's key, setup's card) sit above every surface and tile, so a surface of a mod you add (`ignoreMouse()` or not) is under them. Later in 0.6 (MAN-16): `managr shot` is off until you turn it on in Preferences › Write Mods with AI or install the Agent Skill or the `managr` command there (section 9); `setSetting()` refuses `allowShots` in the `managr` block, from any mod. Later in 0.6, adds only: `windowFrame()` and `windowCoveredBy()`; `managr/ui`'s guarded controls say which app covers their window after `HINT_MS` (`guardHint()`), and wait again when the window moves. Later in 0.6, adds only: `opens` in `mod.json` (MAN-42); `managr/ui`'s `badge()` takes a word and `kind: "warning"`, and `row()` and `permission()` take `tag` (MAN-43). |
| 0.5 | `capabilities` in `mod.json`, each with a `why` (section 2b). Breaks mods that call `appleScript()`, `tabs()`, `focusTab()`, `events()` or `windowImage()` without declaring them; a mod you add also needs a `why` for each. `openFullDiskAccessSettings()` is gone. Built-in mods use Managr's permissions; mods you add keep their helper apps. Later in 0.5, adds only: `wifiName()` and the `location` capability, which Preferences shows as sensitive; `wifiInfo()`, `networkRates()` and the `network` capability; `windows()` and `raiseWindow()`, Managr's own window reader; the `spaces.current` key for spaces providers (section 6a); `modEnabled()`, and switched-off mods no longer load embedded. |
| 0.4 | `props().icon`, the app icon's shape in the rail, and `theme().tile`. Rail mods draw their own icon background, and rail items get the same `props()` as other rail mods. Section 4a lists the calls built-in mods use; `setSetting()` and `writes`. The `"sidestep"` module name is gone: import `managr`. Breaks two things: the old `"sidestep"` module is gone (import `"managr"`), and a rail item's `props().icon` is the icon object, as for any rail mod, not a number. Otherwise adds only. |
| 0.3 | The signal bus: `signals()`, `openSignal()` and `dismissSignal()`. The host module is `managr` (the app was Sidestep; 0.4 dropped the old `"sidestep"` name). Adds only; 0.2 mods work unchanged. |
| 0.2 | `settings` in `mod.json`, `settings()`, and the user's `~/.config/managr/settings.json` (with `surface` overrides and `enabled`). Routes moved into the `rail` and `popover` settings. The `chrome` mod is now `titlebar`. Routes match bundle ids only (no longer app names). Rail items (`rail.items`), `card`, `openPreferences()`, `tiles()`, `openTile()` and `quit()`. `theme().alert`. The rail's 96-point middle width is gone, so rail mods always get `size: "icon"`. Adds only for mods; 0.1 mods work unchanged. |
| 0.1 | First version: `mod.json` (`spec`, `title`, `icon`, `launch`, `stack`, `surface`), the `View` lifecycle, the `managr` module, places and `props()`, routes. |
