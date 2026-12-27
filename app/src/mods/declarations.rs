//! The `managr` module in TypeScript, for editors and for herdr, which
//! checks it against the functions registered.

/// What only managr-preferences sees of the `managr` module (its own
/// functions; declared for others, herdr refuses the module).
pub(super) const PREFERENCES_DECLARATIONS: &str = r#"
  /** Every installed mod, Managr's own (always on) first: for Preferences.
   * `notes` say what it is ("Built in", "A place mods go"…). */
  export function modList(): { name: string; title: string; description: string | null; problem: string | null; icon: string; fixed: boolean; enabled: boolean; builtIn: boolean; yours: boolean; launch: boolean; host: boolean; opens: string[]; inTiles: boolean; app: string; notes: string[] }[];
  /** Which mods each host of Managr's (the rail, popovers) has embedded
   * now, by the host's name: `{ rail: ["apps", "trash"] }`. Null when
   * Managr isn't running. */
  export function hostedMods(): Record<string, string[]> | null;
  /** One mod's page: its settings' schema (those it offers now), their
   * values with defaults filled in, and what it declares it uses. */
  export function modDetail(name: string): { schema: Record<string, { type: string; default: any; title: string; options?: any[]; unit?: string; min?: number; max?: number; needs?: string }>; values: Record<string, any>; capabilities: { name: string; why: string | null }[] };
  /** Sets one of a mod's settings (null clears it): only one its schema
   * declares, of that kind; lists and objects go through modSettings.
   * Null, or what's wrong. */
  export function setModSetting(name: string, key: string, value: any): string | null;
  /** Opens a mod's `.error`, or Managr's log. */
  export function showModLog(name: string): null;
  /** Every theme that can be picked: Managr's own, those that ship, then
   * yours, each with its colours light and dark, or why it can't be used. */
  export function themes(): { name: string; description: string | null; file: string | null; builtIn: boolean; current: boolean; error: string | null; light?: Record<string, string>; dark?: Record<string, string> }[];
  /** Picks a theme (settings.json's managr.theme): null, or what's wrong. */
  export function setTheme(name: string): string | null;
  /** Copies the theme in use to a new file in themes/ and picks it. */
  export function duplicateTheme(): { name?: string; error?: string };
  /** Shows the themes folder in Finder. */
  export function revealThemes(): null;
  /** Clears everything macOS remembers about Managr's own permissions
   * (`tccutil reset All dev.irrg.managr`: window access, Screen Recording,
   * Calendars, Automation and the rest), so it asks again:
   * null, or what failed. Ask first. */
  export function resetPermissions(): string | null;
  /** Switches a mod on or off (not Managr's own). */
  export function setModEnabled(name: string, on: boolean): null;
  /** A mod's block of settings.json as Preferences edits it: yours, with
   * every setting it accepts described (unset ones commented out). */
  export function modSettings(name: string): string;
  /** Saves a mod's block from that text (comments kept): null, or what's
   * wrong. Given `loaded` (the text the editor started from), it refuses
   * when the block has changed since, rather than overwrite that change. */
  export function saveModSettings(name: string, text: string, loaded?: string): string | null;
  /** What's wrong with settings text, or null when it reads. Given the
   * mod whose block it is, what that mod won't use as written too (the
   * rail's `sections`). */
  export function checkSettings(text: string, name?: string): string | null;
  /** When settings.json last changed (ms), to notice edits made elsewhere. */
  export function settingsChanged(): number;
  /** Why settings.json can't be read, if it can't. */
  export function settingsProblem(): string | null;
  /** Why the theme you picked (settings.json's `managr.theme`) isn't
   * used, if it isn't: Managr's own is used meanwhile. */
  export function themeProblem(): string | null;
  /** Makes your copy of a built-in mod and shows it in Finder: null, or why not. */
  export function copyMod(name: string): string | null;
  /** Removes your copy, so the built-in one is used again: null, or why not. */
  export function dropModCopy(name: string): string | null;
  /** Moves a mod you made (not a copy of a built-in) to the Trash, with its
   * helper apps, and takes it out of the rail's items and sections: null,
   * or why not. */
  export function removeMod(name: string): string | null;
  /** Shows your copy of a mod, or the mods folder, in Finder. */
  export function revealMod(name?: string): null;
  /** Managr's permissions, each with the built-in mods using it (from
   * their `capabilities`; `needsRelaunch` when a change waits on a fresh
   * start); the helpers of mods you added (what macOS has decided
   * for each; `running` false: not asked right now); and helper apps no
   * mod of yours uses any more. */
  export function permissions(): Promise<{
    managr: { key: string; title: string; why: string; status: "allowed" | "denied" | "not_asked" | "unknown" | "partial"; label: string; settingsUrl: string; needsRelaunch: boolean; ifNot: string; mods: { title: string; why: string | null }[] }[];
    helpers: { app: string; mod: string; title: string; capabilities: { name: string; why: string | null }[]; running: boolean; permissions: { title: string; why: string; status: "allowed" | "denied" | "not_asked" | "unknown" | "partial"; label: string; settingsUrl: string }[] }[];
    unused: string[];
  }>;
  /** Opens a System Settings page (a permission's `settingsUrl`). */
  export function openSystemSettings(url: string): null;
  /** Starts Managr afresh (permissions it reads only at launch). */
  export function relaunchManagr(): null;
  /** Moves a helper app no mod uses now (`unused` in permissions()) to the Trash. A string says why it couldn't. */
  export function deleteHelper(app: string): string | null;
  /** The `managr` Agent Skill for Claude Code (~/.claude/skills/managr/SKILL.md):
   * missing, Managr's and current, Managr's but older (Update), from a newer
   * Managr, someone else's (`foreign`: ask before replacing), or `blocked`
   * (`why`: a link or folder Managr won't write through). */
  export function skillStatus(): { state: "missing" | "current" | "outdated" | "newer" | "foreign" | "blocked"; path: string; why: string | null };
  /** Installs or updates the skill (a first install of the skill or the
   * command turns `managr shot` on): null, or
   * why not. `replace`: you said to replace one that isn't Managr's. */
  export function installSkill(replace?: boolean): string | null;
  /** The `managr` command's link (~/.local/bin/managr): missing, current, a
   * link `elsewhere` (to `target`; ask before replacing), a `file` of yours
   * (never replaced), or `unavailable` (`why`; `placement` when it's where
   * Managr runs from: its disk image, another disk, macOS's temporary copy
   * of a download, or a quarantined copy outside Applications). `onPath`: whether a new
   * terminal finds ~/.local/bin (null: couldn't tell); else add `line` to
   * `rcFile`. */
  export function cliStatus(): Promise<{ state: "missing" | "current" | "stale" | "elsewhere" | "file" | "unavailable"; path: string; target?: string | null; program?: string; why?: string; placement?: "diskImage" | "otherDisk" | "translocated" | "quarantined" | null; onPath: boolean | null; rcFile: string; line: string }>;
  /** Makes the command's link (a first install turns `managr shot` on, as
   * for the skill): null, or why
   * not. `replace`: you said to replace a link that points elsewhere. */
  export function installCli(replace?: boolean): string | null;
  /** Whether `managr shot` is answered (`managr.allowShots`): off until
   * you turn it on, or first install the skill or the command. */
  export function shotsAllowed(): boolean;
  /** Turns `managr shot` on or off: null, or why it couldn't. */
  export function setShotsAllowed(on: boolean): string | null;
  /** Makes a new mod of yours (a minimal one that passes `managr check`)
   * and its starter prompt for a coding agent; or why not (an odd name, a
   * built-in's name, something already there). */
  export function newMod(name: string): { name: string; path: string; prompt: string } | { error: string };
  /** Opens Terminal at a mod of yours. */
  export function openInTerminal(name: string): null;
  /** The page Preferences was asked to open at (`openPreferences(page)`),
   * once; null when none. */
  export function preferencesPage(): "ai" | null;
"#;

/// What only the setup mod sees of the `managr` module.
pub(super) const SETUP_DECLARATIONS: &str = r#"
  /** Asks macOS for window access: the first time in a run with its prompt
   * (on 27.3 and later for all apps, which puts Managr under + › Recently
   * Requested), then opens the System Settings page. */
  export function askWindowAccess(): null;
  /** Saves what setup did in state.json: `done`, `later` (true or false),
   * `windows` ("skipped", or null to clear it). Throws for anything else. */
  export function saveSetupState(patch: { done?: boolean; later?: boolean; windows?: "skipped" | null }): null;
  /** The Dock's edge, as the rail's `side` names it. */
  export function dockEdge(): "left" | "bottom" | "right";
"#;

/// What a mod sees of the `managr` module, for editors.
pub(super) const DECLARATIONS: &str = r#"declare module "managr" {
  /** True while `Managr check` loads the mod (false in Managr): skip side
   * effects with `if (checking()) return;`. During a check, verbs that act
   * on the world do nothing and warn, and settings() gives the defaults. */
  export function checking(): boolean;
  /** The screens, in points from the main screen's top left: the whole
   * screen and the part the menu bar and Dock leave. The main screen first. */
  export function screens(): { frame: Rect; visible: Rect; main: boolean }[];
  /** The pointer anywhere on screen, in the same points, and the mouse
   * buttons held down anywhere (bit 1 left, bit 2 right): a pop-up closes
   * itself on a press outside it. */
  export function pointer(): { x: number; y: number; buttons: number };
  /** Opens a mod as a pop-up surface (a menu, a popover): over other
   * windows, drawn entirely by that mod, at `frame` until it moves itself.
   * `props` reach its `props()`, with `surface` (its id). Opening one with
   * the `key` of an open one replaces it. With `fit`, its window takes the
   * size the mod draws at, no taller than the screen allows: `"start"` (or
   * true) keeps its top edge, `"end"` its bottom (it grows upward),
   * `"center"` its middle (it grows both ways, then moves to stay on the
   * screen). Returns its id. A mod you add opens under keys of its own
   * (never replacing one of Managr's), and a built-in it opens runs without
   * permissions. */
  export function openSurface(mod: string, options?: { frame?: Rect; props?: Record<string, any>; key?: string; fit?: boolean | "start" | "end" | "center" }): number;
  /** Whether the window this mod is drawn in is clear to act in: on
   * screen, the key window, and no other window (any app's) over it.
   * managr/ui's `guarded` buttons work only once it's been true for half a
   * second. True in a check. */
  export function windowClear(): boolean;
  /** The frame of the window this mod is drawn in, in points from the
   * main screen's top left (null when it has none). managr/ui's guarded
   * controls wait again when it moves. A fixed frame in a check. */
  export function windowFrame(): Rect | null;
  /** The name of the app whose window covers the one this mod is drawn
   * in (the frontmost that overlaps it), or null when nothing does. Only
   * apps' names, never windows' titles. managr/ui's guarded controls show
   * it in their hint. Null in a check. */
  export function windowCoveredBy(): string | null;
  /** A value mods share (null if unset), kept in memory while Managr
   * runs: for mods that work together, like two app groups sharing a drag.
   * Any mod reads the rail's keys (rail.frame, lit, app-drag, app-drop),
   * a provider's (spaces.current) and keys under its own name; another
   * mod's key needs the `shared` capability. */
  export function shared(key: string): any;
  /** Sets a shared value (null clears it). Only keys under the mod's own
   * name (`<name>` or `<name>.…`): the rail's keys are Managr's own mods',
   * `spaces.*` the spaces provider's, and any other key throws. */
  export function share(key: string, value: any): null;
  /** The order this space's apps were dragged into (bundle ids), kept in
   * state.json; apps not in it go after. */
  export function appOrder(): string[];
  export function setAppOrder(order: string[]): null;
  /** Whether a mod is switched on (Preferences › Mods; Managr's own always
   * are). A switched-off mod doesn't load anywhere, embedded included. */
  export function modEnabled(name: string): boolean;
  /** A mod's title (its mod.json's), or its name. */
  export function modTitle(name: string): string;
  /** A mod's length along the rail as a section: its mod.json's `length`
   * (points at the standard icon size), or null when it has none. */
  export function modLength(name: string): number | null;
  /** The mod open as a surface under `key` (openSurface's), or null. */
  export function openSurfaceKey(key: string): string | null;
  /** Closes a surface by id (one that's already closed is fine). A mod
   * you add closes only surfaces it opened. */
  export function closeSurface(id: number): null;
  /** Moves and sizes the window this mod is in (a surface), in the same
   * points. A mod you add: only a window of its own, not one it's embedded in. */
  export function setFrame(rect: Rect): null;
  /** Shows or hides the window this mod is in (a surface); hidden, it
   * keeps running. A mod you add: only a window of its own. */
  export function setVisible(visible: boolean): null;
  /** The window server id of an app's (by pid) front window, from the
   * window server itself (Accessibility's focus can lag between two
   * windows of one app); null when it has none on screen. */
  export function frontWindow(pid: number): number | null;
  /** How a mod's box looks: its `mod.json` surface with the user's
   * `surface` overrides on top, or null when it declares none. */
  export function surface(mod: string): { glass: boolean; tint: number; radius: number; edge: boolean; shadow: boolean } | null;
  /** While true, clicks pass through this mod's window to what's under it.
   * A mod you add: only a window of its own. */
  export function ignoreMouse(through: boolean): null;
  export type Rect = { x: number; y: number; width: number; height: number };
  /** Running apps that show in the Dock, in launch order. `icon` is a path
   * for `image()`, rendered for 40 pt (appIcon for other sizes); `active` is the app in front; `helper` marks macOS helpers
   * (in /System/Library) that most surfaces leave out. */
  export function apps(): { name: string; bundle: string; icon: string; active: boolean; hidden: boolean; helper: boolean }[];
  /** An app's icon for image(), drawn for `size` points (40 unless given);
   * null when it has none. */
  export function appIcon(bundle: string, size?: number): string | null;
  /** A tile's mod (Managr's own window, by its title), or null. */
  export function tileOf(windowTitle: string): { name: string; title: string; icon: string } | null;
  /** Closes a tile (by its window's pid; any other process is refused).
   * Needs the `controlApps` capability. */
  export function closeTile(pid: number): null;
  /** herdr's agents and terminals; is_agent false for a plain terminal.
   * Needs the `agents` capability. */
  export function agents(): { terminal: string; name: string; detail: string; folder: string | null; activity: "blocked" | "error" | "working" | "done" | "idle"; is_agent: boolean; place: string | null }[];
  /** Whether herdr's Asks panel is installed and has something waiting. */
  export function asksWaiting(): boolean;
  /** Shows a herdr terminal (agents()'s `terminal`) and brings Herdr
   * forward. Needs the `agents` capability. */
  export function focusPane(terminal: string): null;
  /** The badges the Dock shows, by the Dock item's title (usually the app's
   * name). Needs Accessibility, which Managr has, and the `badges`
   * capability. */
  export function dockBadges(): Promise<{ name: string; badge: string }[]>;
  /** Every regular app's standard windows, read by Managr itself through
   * Accessibility (no window engine): apps in launch order, each app's
   * windows front to back. `id` is the window server id (what windowImage
   * and raiseWindow take, and a spaces provider's window ids); `frame` in
   * the same points as screens(); `focused` is the front app's main window.
   * Kept live as windows open, close, move, retitle and minimize. Only the
   * current macOS Space's windows; empty without Accessibility, and in tiles.
   * Needs the `windows` capability. */
  export function windows(): { id: number; pid: number; bundle: string; app: string; title: string; frame: Rect; minimized: boolean; focused: boolean }[];
  /** Brings a window from windows() forward (unminimized, raised) and its
   * app to the front; false when no window has that id. Needs the
   * `windows` capability. */
  export function raiseWindow(id: number): boolean;
  /** The switched-on mod that provides `kind` ("spaces"), by name; null
   * when none is on (then there are no spaces: the rail is a Dock). None
   * ships with Managr: a provider is a mod you add (a Rift mod, say). */
  export function provider(kind: string): string | null;
  /** Asks the switched-on provider of `kind` to do something: for
   * "spaces", `switch {index}`, `moveWindow {window, index}` (a window
   * server id), `bring {window, index}`, `focus {window}`. Resolves nothing; returns the provider's
   * name. Throws when no provider is on, or it isn't taking requests. */
  export function request(kind: string, verb: string, args?: any): string;
  /** For a mod with `"provides"` in its mod.json: the next request for it,
   * `{ verb, args, from, at }` (`from` the asking mod). Loop on it in
   * cx.spawn. Requests older than 2 s are dropped. */
  export function nextRequest(): Promise<{ verb: string; args: any; from: string; at: number }>;
  /** Brings an app forward, opening it (or a window of it) if needed.
   * Needs the `controlApps` capability. */
  export function activateApp(bundle: string): null;
  /** An app's name, from where it's installed (its bundle id if it isn't). */
  export function appName(bundle: string): string;
  /** Shows an app in the Finder. */
  export function revealApp(bundle: string): null;
  /** Hides every running copy of an app. Needs the `controlApps` capability. */
  export function hideApp(bundle: string): null;
  /** Quits every running copy of an app. Needs the `controlApps`
   * capability; Managr itself only Managr's own mods quit (or hide). */
  export function quitApp(bundle: string): null;
  /** The theme in use (mods/README.md, "Themes"), for the current
   * appearance: colours as hex strings (`#rrggbbaa`; `alert`, `quiet` and
   * `onAlert` are `#rrggbb` while opaque), then the font, the type scale,
   * the radius and space scales and component tokens, in points. `alert`
   * is for what needs attention (today's date, an event about to start);
   * `quiet` is a badge that isn't urgent, and `onAlert` the text on either.
   * With the theme's overrides for this mod, if it has any (its `mods`
   * block, "One mod's own look"). */
  export function theme(): Theme;
  export type TypeStyle = { size: number; weight: number };
  export type Theme = {
    dark: boolean;
    rail: string; column: string; fg: string; muted: string; dim: string; border: string;
    tile: string; alert: string; quiet: string; onAlert: string;
    surface: string; raised: string; hover: string; selected: string; input: string;
    accent: string; onAccent: string; solid: string; onSolid: string; selection: string;
    working: string; blocked: string; done: string; idle: string;
    field: string; disabled: string; focus: string; control: string; controlHover: string;
    accentHover: string; danger: string; warning: string; chartA: string; chartB: string;
    iconBlue: string; iconGreen: string; iconOrange: string; iconPurple: string; iconTeal: string;
    iconGray: string; onIcon: string;
    /** The theme's name: "managr", "loud", or your file's. */
    name: string;
    /** The font family (".SystemUIFont" is San Francisco). */
    font: string;
    type: { title: TypeStyle; headline: TypeStyle; body: TypeStyle; label: TypeStyle; footnote: TypeStyle; caption: TypeStyle };
    /** Corner radii: xs, sm, md, lg, xl, 2xl, 3xl, 4xl, full, and any a theme adds. */
    radius: Record<string, number>;
    /** Spacing: "1" (2 points) to "12" (24), and any a theme adds. */
    space: Record<string, number>;
    /** Sizes in points. Heights are minimums: use `.min_h()`. */
    component: {
      line: { width: number };
      focus: { width: number; gap: number };
      icon: { size: number; smallSize: number; largeSize: number; tileSize: number; tileGlyph: number; tileRadius: number };
      row: { height: number; actionHeight: number; tallHeight: number; radius: number; paddingX: number; gap: number };
      button: { height: number; largeHeight: number; radius: number; largeRadius: number; paddingX: number; gap: number };
      switch: { width: number; height: number; radius: number; knobWidth: number; knobHeight: number };
      field: { height: number; radius: number; paddingX: number };
      badge: { height: number; radius: number; paddingX: number; dot: number };
      menu: { width: number; padding: number; radius: number };
      card: { width: number; radius: number; paddingX: number; paddingY: number };
      section: { gap: number; headingGap: number; radius: number; paddingY: number };
      tile: { padding: number; barHeight: number; closeSize: number; sidebarWidth: number; sidebarInset: number; sidebarRadius: number };
      rail: { radius: number; padding: number; gap: number; dot: number };
    };
  };
  /** Runs AppleScript and resolves to its result as text. Each app asks once
   * before Managr may control it. Needs an `automation:` capability. */
  export function appleScript(source: string): Promise<string>;
  /** A browser's tabs (Safari, Chrome and its kin, Arc, Dia, Firefox…),
   * through Apple Events: macOS asks for Automation the first time. Null
   * for an app that isn't a browser Managr knows. */
  export function tabs(bundle: string): Promise<null | { window: number; index: number; title: string; url: string; active: boolean }[]>;
  /** Brings a tab from tabs() (and its window) to the front. */
  export function focusTab(bundle: string, tab: { window: number; index: number }): null;
  /** Which mod the routes (`routes` in the rail's or popover's settings)
   * give an app, by bundle id: a mod name, or null for none. */
  export function route(bundle: string, place: "rail" | "popover"): string | null;
  /** Whether Managr ships a Lucide icon by that name, for
   * `svg("icons/<name>.svg")`. */
  export function hasIcon(name: string): boolean;
  /** A time zone at a moment, from macOS's time zone database: `offset` in
   * minutes ahead of UTC (540 for Tokyo, -240 for New York in summer), its
   * abbreviation as macOS gives it ("EDT", "GMT+9"), whether daylight saving time is on, and
   * its name. `zone` null for this Mac's; `at` in milliseconds since 1970
   * (Date.now() if omitted). Throws for a zone macOS doesn't know. */
  export function zoneTime(zone: string | null, at?: number): { offset: number; abbreviation: string; dst: boolean; name: string };
  /** Captures a window at most `maxWidth` pixels wide; resolves to a path for
   * `image()` and its size in pixels. Needs Screen Recording permission. */
  export function windowImage(id: number, maxWidth: number): Promise<{ path: string; width: number; height: number }>;
  /** This mod's settings (or another mod's, by name): the defaults from its
   * mod.json `settings`, then what the user set in
   * ~/.config/managr/settings.json. Another mod's block is open when it's
   * Managr's own (`managr`, `rail`, a built-in's); any other needs the
   * `shared` capability. */
  export function settings(block?: string): Record<string, any>;
  /** Saves one of this mod's settings in settings.json (null clears it),
   * keeping the user's comments. Another mod's block only if this mod's
   * mod.json lists it in `"writes"`; a block of Managr's own (`managr`, or
   * a built-in mod's such as `rail`) needs the `managrSettings` capability
   * too. Throws if the save fails. */
  export function setSetting(key: string, value: any, block?: string): null;
  /** Where this copy of the mod is and how big: place "rail", "popover" or
   * "tile"; size "icon" (rail), "card" (popover, tile) or "titlebar"; width
   * and height in points (0 height: as tall as it draws). In the rail and
   * popovers, `app` (bundle id) and `name`; in tiles, `title`. */
  export function props(): { place: string; size: string; width: number; height: number; icon?: { size: number; radius: number; inset: number }; app?: string; name?: string; title?: string };
  /** Closes the window this mod is in (for title bar mods). A mod you add
   * closes only a window of its own (its tile or surface), never one it's
   * embedded in, such as the rail. */
  export function closeWindow(): null;
  /** Starts moving the window with the pointer; call on mouse down. A
   * mod you add: only a window of its own. */
  export function moveWindow(): null;
  /** Opens Managr's Preferences, at `page` when given: "ai" is Mods › New
   * Mod with AI…. */
  export function openPreferences(page?: "ai"): null;
  /** Window access now (it changes at any time; no prompt): "allowed",
   * "partial" (on macOS 27.3 and later, allowed for some apps only: Choose
   * Apps), or "denied". `page` is System Settings' name for it on this
   * macOS, `byHand` whether it's added there by hand in several steps
   * (27.3 and later) rather than switched on, `url` the page's link. */
  export function windowAccess(): { status: "allowed" | "partial" | "denied"; page: string; byHand: boolean; url: string };
  /** What setup did, from state.json: null before it ran. `done` when it
   * was finished (or Managr was set up before setup existed), `later` after
   * Set Up Later, `windows` "skipped" after Not Now. */
  export function setupState(): { done?: boolean; later?: boolean; windows?: "skipped"; existing?: boolean; at?: number } | null;
  /** Opens Managr's setup card beside the rail, at a step when given
   * (another is refused). Only Managr's own mods open it. */
  export function openSetup(step?: "rail" | "windows" | "dock" | "finished"): null;
  /** The mods that open as tiles, by folder name and title; `popOut` false
   * when the mod.json says rail cards and menus don't offer Open as Window. */
  export function tiles(): Array<{ name: string; title: string; popOut: boolean }>;
  /** Opens a mod (by folder name) as a tile; refused for a mod that isn't
   * there or is switched off, and, from a mod you add, one tiles() doesn't
   * list. */
  export function openTile(name: string): null;
  /** The Wi-Fi network's name; null when Location isn't allowed, Wi-Fi
   * isn't connected, or macOS won't say. macOS asks for Location the first
   * time. Needs the "location" capability. */
  export function wifiName(): Promise<string | null>;
  /** The Wi-Fi link, or null when Wi-Fi is off or not joined. `ssid` only
   * for a built-in mod that also declares "location", once Location is
   * allowed (this never asks). Needs the "network" capability. */
  export function wifiInfo(): Promise<{ ssid: string | null; rssi: number; noise: number; channel: number; band: "2.4" | "5" | "6" | null; width: number | null; txRate: number; security: string; interface: string; ip: string | null; router: string | null } | null>;
  /** Bytes a second sent (up) and received (down) on the primary
   * interface since the last call (null on the first); null without a
   * network. Needs the "network" capability. */
  export function networkRates(): { interface: string; up: number | null; down: number | null } | null;
  /** The public IP address, from one HTTPS request to Cloudflare
   * (1.1.1.1/cdn-cgi/trace) made now; null when it fails. `family` is
   * "IPv4" or "IPv6", `at` when it answered, in milliseconds since 1970.
   * Nothing is kept: call it when the person asks, never on a timer.
   * Needs the "publicIP" capability. */
  export function publicIP(): Promise<{ ip: string; family: "IPv4" | "IPv6"; at: number } | null>;
  /** Quits Managr. Only Managr's own mods may: a mod you add is refused
   * (closeWindow closes its own window). */
  export function quit(): null;
  /** The live signals (things that want you, sent to Managr's bus), most
   * urgent first. A signal with no `app` belongs to no app on the rail.
   * Needs the `signals` capability (so do openSignal and dismissSignal). */
  export function signals(): Array<{ source: string; id: string; kind: string; title: string; detail?: string; urgency?: "low" | "normal" | "high"; app?: string; created: string; updated: string; actions?: Array<{ type: string; label?: string }> }>;
  /** Runs a signal's first action (opens its URL, brings its app forward…). */
  export function openSignal(source: string, id: string): null;
  /** Hides a signal until its sender sends it again with a newer `updated`. */
  export function dismissSignal(source: string, id: string): null;
  /** Calendar events overlapping [from, to), in seconds since 1970, all-day
   * ones first. macOS asks once before Managr may read calendars. */
  export function events(from: number, to: number): Promise<Array<{ title: string; start: number; end: number; allDay: boolean; calendar: string; color: string; location: string | null }>>;
}
"#;

#[cfg(test)]
mod tests {
    #[test]
    fn the_theme_type_has_every_role_and_token() {
        // managr.d.ts's braces balance (a stray one breaks every editor).
        let depth = super::DECLARATIONS.chars().try_fold(0i32, |d, c| {
            let d = d + match c { '{' => 1, '}' => -1, _ => 0 };
            (d >= 0).then_some(d)
        });
        assert_eq!(depth, Some(0), "unbalanced braces in DECLARATIONS");
        // managr.d.ts's Theme, from theme.rs's lists.
        let ty = super::DECLARATIONS.split("export type Theme = {").nth(1).and_then(|s| s.split("\n  };").next()).expect("a Theme type");
        for role in crate::theme::ROLES {
            assert!(ty.contains(&format!(" {role}: string;")), "Theme lacks {role}");
        }
        for (group, tokens) in crate::theme::COMPONENTS {
            let line = ty.lines().find(|l| l.trim_start().starts_with(&format!("{group}: {{"))).unwrap_or_else(|| panic!("Theme lacks component.{group}"));
            for token in *tokens {
                assert!(line.contains(&format!(" {token}: number")), "Theme lacks component.{group}.{token}");
            }
        }
    }
}
