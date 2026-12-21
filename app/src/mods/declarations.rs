//! The `managr` module in TypeScript, for editors and for herdr, which
//! checks it against the functions registered.

/// What only managr-preferences sees of the `managr` module (its own
/// functions; declared for others, herdr refuses the module).
pub(super) const PREFERENCES_DECLARATIONS: &str = r#"
  /** Every installed mod, Managr's own (always on) first: for Preferences.
   * `notes` say what it is ("Built in", "A place mods go"…). */
  export function modList(): { name: string; title: string; icon: string; fixed: boolean; enabled: boolean; builtIn: boolean; yours: boolean; notes: string[] }[];
  /** Switches a mod on or off (not Managr's own). */
  export function setModEnabled(name: string, on: boolean): null;
  /** A mod's block of settings.json as Preferences edits it: yours, with
   * every setting it accepts described (unset ones commented out). */
  export function modSettings(name: string): string;
  /** Saves a mod's block from that text (comments kept): null, or what's
   * wrong. Given `loaded` (the text the editor started from), it refuses
   * when the block has changed since, rather than overwrite that change. */
  export function saveModSettings(name: string, text: string, loaded?: string): string | null;
  /** What's wrong with settings text, or null when it reads. */
  export function checkSettings(text: string): string | null;
  /** When settings.json last changed (ms), to notice edits made elsewhere. */
  export function settingsChanged(): number;
  /** Why settings.json can't be read, if it can't. */
  export function settingsProblem(): string | null;
  /** Makes your copy of a built-in mod and shows it in Finder: null, or why not. */
  export function copyMod(name: string): string | null;
  /** Removes your copy, so the built-in one is used again: null, or why not. */
  export function dropModCopy(name: string): string | null;
  /** Shows your copy of a mod, or the mods folder, in Finder. */
  export function revealMod(name?: string): null;
  /** Managr's permissions, each with the built-in mods using it (from
   * their `capabilities`; `action` "allow" is Managr's Open panel,
   * "settings" System Settings; `needsRelaunch` when a change waits on a
   * fresh start); the helpers of mods you added (what macOS has decided
   * for each; `running` false: not asked right now); and helper apps no
   * mod of yours uses any more. */
  export function permissions(): Promise<{
    managr: { key: string; title: string; why: string; status: "allowed" | "denied" | "not_asked" | "unknown"; label: string; settingsUrl: string; action: "allow" | "settings"; needsRelaunch: boolean; ifNot: string; mods: { title: string; why: string | null }[] }[];
    helpers: { app: string; mod: string; title: string; capabilities: { name: string; why: string | null }[]; running: boolean; permissions: { title: string; why: string; status: "allowed" | "denied" | "not_asked" | "unknown"; label: string; settingsUrl: string }[] }[];
    unused: string[];
  }>;
  /** Shows Managr's Open panel for the menu bar's settings file, so it can
   * hide menu bar items. */
  export function allowMenuBarFile(): null;
  /** Opens a System Settings page (a permission's `settingsUrl`). */
  export function openSystemSettings(url: string): null;
  /** Starts Managr afresh (permissions it reads only at launch). */
  export function relaunchManagr(): null;
  /** Moves a helper app no mod uses now (`unused` in permissions()) to the Trash. A string says why it couldn't. */
  export function deleteHelper(app: string): string | null;
"#;

/// What a mod sees of the `managr` module, for editors.
pub(super) const DECLARATIONS: &str = r#"declare module "managr" {
  /** Managr's colors, as hex strings, for the current appearance. `alert` is for what needs
   * attention (today's date, an event about to start); `quiet` is a badge
   * that isn't urgent, and `onAlert` the text on either. */
  /** The screens, in points from the main screen's top left: the whole
   * screen and the part the menu bar and Dock leave. The main screen first. */
  export function screens(): { frame: Rect; visible: Rect; main: boolean }[];
  /** The pointer anywhere on screen, in the same points, and the mouse
   * buttons held down anywhere (bit 1 left, bit 2 right): a pop-up closes
   * itself on a press outside it. */
  export function pointer(): { x: number; y: number; buttons: number; synthetic: boolean };
  /** Opens a mod as a pop-up surface (a menu, a popover): over other
   * windows, drawn entirely by that mod, at `frame` until it moves itself.
   * `props` reach its `props()`, with `surface` (its id). Opening one with
   * the `key` of an open one replaces it. With `fit`, its window takes the
   * size the mod draws at, no taller than the screen allows: `"start"` (or
   * true) keeps its top edge, `"end"` its bottom (it grows upward),
   * `"center"` its middle (it grows both ways, then moves to stay on the
   * screen). Returns its id. */
  export function openSurface(mod: string, options?: { frame?: Rect; props?: Record<string, any>; key?: string; fit?: boolean | "start" | "end" | "center" }): number;
  /** A value every mod can read (null if unset), kept in memory while
   * Managr runs: for mods that work together, like two app groups sharing
   * a drag. */
  export function shared(key: string): any;
  /** Sets a shared value (null clears it). */
  export function share(key: string, value: any): null;
  /** The order this space's apps were dragged into (bundle ids), kept in
   * state.json; apps not in it go after. */
  export function appOrder(): string[];
  export function setAppOrder(order: string[]): null;
  /** A mod's title (its mod.json's), or its name. */
  export function modTitle(name: string): string;
  /** The mod open as a surface under `key` (openSurface's), or null. */
  export function openSurfaceKey(key: string): string | null;
  /** Closes a surface by id (one that's already closed is fine). */
  export function closeSurface(id: number): null;
  /** Moves and sizes the window this mod is in (a surface), in the same points. */
  export function setFrame(rect: Rect): null;
  /** Shows or hides the window this mod is in (a surface); hidden, it
   * keeps running. */
  export function setVisible(visible: boolean): null;
  /** The window server id of an app's (by pid) front window, from the
   * window server itself (the window engine's focus can lag between two
   * windows of one app); null when it has none on screen. */
  export function frontWindow(pid: number): number | null;
  /** How a mod's box looks: its `mod.json` surface with the user's
   * `surface` overrides on top, or null when it declares none. */
  export function surface(mod: string): { glass: boolean; tint: number; radius: number; edge: boolean; shadow: boolean } | null;
  /** While true, clicks pass through this mod's window to what's under it. */
  export function ignoreMouse(through: boolean): null;
  /** Writes a line to Managr's log, under the mod's name: one line, cut
   * to 300 characters, at most 10 a minute (the rest are dropped). Say
   * what's worth knowing once, not on every poll. */
  export function log(text: string): null;
  /** Puts this mod's window (a surface) over the menu bar and its items,
   * still under menus; false puts it back. */
  export function overMenuBar(over: boolean): null;
  /** The main screen's menu bar: its frame, and whether it shows (not in
   * a full-screen app's space, or while it hides itself); null when the
   * window server lists none. */
  export function menuBar(): { frame: Rect; shown: boolean } | null;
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
  /** Closes a tile (by its window's pid). */
  export function closeTile(pid: number): null;
  /** herdr's agents and terminals; is_agent false for a plain terminal. */
  export function agents(): { terminal: string; name: string; detail: string; folder: string | null; activity: "blocked" | "error" | "working" | "done" | "idle"; is_agent: boolean; place: string | null }[];
  /** Whether herdr's Asks panel is installed and has something waiting. */
  export function asksWaiting(): boolean;
  /** Shows a herdr terminal (agents()'s `terminal`) and brings Herdr forward. */
  export function focusPane(terminal: string): null;
  /** The badges the Dock shows, by the Dock item's title (usually the app's
   * name). Needs Accessibility, which Managr has. */
  export function dockBadges(): Promise<{ name: string; badge: string }[]>;
  /** The spaces and their windows, from the window engine (Rift), in order;
   * null while it isn't running or hasn't answered yet. A window's `id` and
   * `window_server_id` are what focusWindow and moveWindowToSpace take. */
  export function spaces(): null | {
    index: number; name: string; is_active: boolean; window_count: number;
    windows: { id: { pid: number; idx: number }; window_server_id?: number; title: string; bundle_id?: string; app_name?: string; is_focused: boolean; is_floating: boolean }[];
  }[];
  /** Why the window engine isn't answering, while it isn't; else null. */
  export function windowEngineStatus(): string | null;
  /** Whether the window engine manages windows now (⌥Z): when off, it
   * watches windows but moves none, and switching spaces shows nothing. */
  export function managed(): boolean;
  /** Turns managing windows on or off, as ⌥Z does. */
  export function setManaged(on: boolean): null;
  export function switchSpace(index: number): null;
  /** Moves a window (by its window_server_id) to a space, staying here. */
  export function moveWindowToSpace(windowServerId: number, index: number): null;
  /** Brings a window from spaces() forward. */
  export function focusWindow(window: { id: { pid: number; idx: number }; window_server_id?: number }): null;
  /** Brings an app forward, opening it (or a window of it) if needed. */
  export function activateApp(bundle: string): null;
  /** An app's name, from where it's installed (its bundle id if it isn't). */
  export function appName(bundle: string): string;
  /** Shows an app in the Finder. */
  export function revealApp(bundle: string): null;
  export function hideApp(bundle: string): null;
  export function quitApp(bundle: string): null;
  export function theme(): { dark: boolean; rail: string; column: string; fg: string; muted: string; dim: string; border: string; tile: string; alert: string; quiet: string; onAlert: string };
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
   * give an app, by bundle id: a mod name, or null for none. For a menu
   * bar item ("menuBarIcon", "menuBarCard": the Menu Bar mod's routes),
   * pass its names: key, id and bundle id. */
  export function route(bundle: string | string[], place: "rail" | "popover" | "menuBarIcon" | "menuBarCard"): string | null;
  /** Which space each app was last used in (bundle id → space index), so a
   * windowless app can show in that space only. */
  export function lastSpaces(): Record<string, number>;
  /** Whether Managr ships a Lucide icon by that name, for
   * `svg("icons/<name>.svg")`. */
  export function hasIcon(name: string): boolean;
  /** How far the window engine keeps windows from the screen's left, right
   * and bottom edges, in points (room for a rail); applies live. */
  export function setGaps(left: number, right: number, bottom: number): null;
  /** Captures a window at most `maxWidth` pixels wide; resolves to a path for
   * `image()` and its size in pixels. Needs Screen Recording permission. */
  export function windowImage(id: number, maxWidth: number): Promise<{ path: string; width: number; height: number }>;
  /** This mod's settings (or another mod's, by name): the defaults from its
   * mod.json `settings`, then what the user set in
   * ~/.config/managr/settings.json. */
  export function settings(block?: string): Record<string, any>;
  /** Saves one of this mod's settings in settings.json (null clears it),
   * keeping the user's comments. Another mod's block only if this mod's
   * mod.json lists it in `"writes"`. Throws if the save fails. */
  export function setSetting(key: string, value: any, block?: string): null;
  /** Where this copy of the mod is and how big: place "rail", "popover" or
   * "tile"; size "icon" (rail), "card" (popover, tile) or "titlebar"; width
   * and height in points (0 height: as tall as it draws). In the rail and
   * popovers, `app` (bundle id) and `name`; in tiles, `title`. */
  export function props(): { place: string; size: string; width: number; height: number; icon?: { size: number; radius: number; inset: number }; app?: string; name?: string; title?: string };
  /** Closes the window this name is in (for title bar mods). */
  export function closeWindow(): null;
  /** Starts moving the window with the pointer; call on mouse down. */
  export function moveWindow(): null;
  /** Opens Managr's Preferences. */
  export function openPreferences(): null;
  /** The mods that open as tiles, by folder name and title. */
  export function tiles(): Array<{ name: string; title: string }>;
  /** Opens a mod (by folder name) as a tile in the current space. */
  export function openTile(name: string): null;
  /** The battery's charge (0–100), whether it's charging and whether the
   * Mac is plugged in; null on a Mac without a battery. */
  export function battery(): { percent: number; charging: boolean; plugged: boolean } | null;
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
  /** What describer mods (mod.json `describes`, a describe.js) say about
   * menu bar items: one answer per item, in order, or null where none
   * describes it. `icon` is a Lucide icon Managr ships. */
  export function describeItems(items: { id?: string; bundle: string; app?: string; ident?: string; title?: string }[]): ({ name?: string; state?: string; icon?: string } | null)[];
  /** Opens System Settings at Privacy & Security › Accessibility. */
  export function openAccessibilitySettings(): null;
  /** Quits Managr. */
  export function quit(): null;
  /** The live signals (things that want you, sent to Managr's bus), most
   * urgent first. A signal with no `app` belongs to no app on the rail. */
  export function signals(): Array<{ source: string; id: string; kind: string; title: string; detail?: string; urgency?: "low" | "normal" | "high"; app?: string; created: string; updated: string; actions?: Array<{ type: string; label?: string }> }>;
  /** Runs a signal's first action (opens its URL, brings its app forward…). */
  export function openSignal(source: string, id: string): null;
  /** Hides a signal until its sender sends it again with a newer `updated`. */
  export function dismissSignal(source: string, id: string): null;
  /** The items in the main screen's menu bar, left to right (macOS 27
   * and later; [] before). `id` stays the same while the item does;
   * `frame` is in points from the main screen's top left. Needs the
   * `menuBar` capability, and Accessibility (Managr's for a built-in mod,
   * its helper's for yours). */
  export function menuBarItems(): Promise<{ id: string; app: string; bundle: string; title: string; frame: Rect; hidden: boolean }[]>;
  /** How far everything drawn in the main screen's menu bar's items
   * reaches (Managr's own item and ones not listed by menuBarItems()
   * among them), in points from the main screen's top left; null when
   * nothing is, or before macOS 27. Needs the `menuBar` capability. */
  export function menuBarDrawn(): Promise<{ x: number; width: number } | null>;
  /** What Managr hides in the menu bar while the Menu Bar band is in the
   * rail (`hide_in_menu_bar`): ids of apps and Apple's items it switched
   * off, apps that hide their item only after a restart (`restart`), and
   * why it can't (the menu bar's file not allowed yet), if it can't. */
  export function menuBarHiding(): { hidden: string[]; restart: { bundle: string; name: string }[]; error?: string | null };
  /** Quits an app on menuBarHiding()'s `restart` list politely and opens
   * it again once it has quit (up to 10 s). Fails, leaving the app alone,
   * when it didn't quit. Needs the `menuBarHiding` capability. */
  export function restartApp(bundle: string): Promise<boolean>;
  /** Opens a menu bar item as a click would; true if done. */
  export function pressItem(id: string): Promise<boolean>;
  /** The front app's menus in the main screen's menu bar (Apple, File,
   * Edit…): the frame around them and the app's bundle id; null when it
   * has none there. Needs the `menuBar` capability. */
  export function appMenus(): Promise<{ x: number; y: number; width: number; height: number; bundle: string | null } | null>;
  /** A menu bar item's menu, read without it showing; null when it has
   * none (it opens a popover or window). `index` is what runMenuEntry takes. */
  export function itemMenu(id: string): Promise<MenuEntry[] | null>;
  export type MenuEntry = { title: string; enabled: boolean; checked: boolean; index: number; children?: MenuEntry[] };
  /** Runs an entry of an item's menu by its indexes (submenus down); true if done. */
  export function runMenuEntry(id: string, path: number[]): Promise<boolean>;
  /** Calendar events overlapping [from, to), in seconds since 1970, all-day
   * ones first. macOS asks once before Managr may read calendars. */
  export function events(from: number, to: number): Promise<Array<{ title: string; start: number; end: number; allDay: boolean; calendar: string; color: string; location: string | null }>>;
}
"#;
