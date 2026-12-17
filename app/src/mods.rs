//! Mods: views written the way herdr mods are, as a folder with a
//! `main.js` that exports a `View`, run by herdr's own mod runtime
//! (herdr-shell). Managr's host module, `managr`, plays the part herdr's
//! `herdr` module does: what a mod can read and do.
//!
//! Which mod goes where is decided by routes in the rail's and popovers'
//! settings (`routes`, defaults in their mod.json), read top to bottom like a
//! router's routes: the first that matches the app wins, `*` last:
//!
//! ```json
//! { "popover": { "routes": [
//!   { "match": ["com.apple.Music"], "mod": "music" },
//!   { "match": ["*"], "mod": "window" }
//! ] } }
//! ```
//!
//! `match`: bundle ids, `*` for any run of characters (`"com.microsoft.*"`).
//! With no route for an app, the rail shows the app's icon and the popover
//! its windows; `"none"` means the same.
//! A mod asks `props()` where it is and how big (`place`, `size`: icon,
//! tile or card, `width`, `height`, the app `icon`'s shape in the rail,
//! and the `app` it's drawn for).
//!
//! Mods live in `~/Library/Application Support/Managr/mods/` (yours) and
//! built into the app (the repo's `mods/` folder); one folder each, yours
//! overriding a built-in of the same name. Their storage is in
//! `~/Library/Application Support/Managr/storage/`.

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{AnyView, App, Hsla, Rgba, Window};
use herdr_shell::policy::Policy;
use herdr_shell::{Capabilities, HostError, HostModule, HostObject, HostValue, ShellRuntime};

use crate::palette;

/// What only managr-preferences sees of the `managr` module (its own
/// functions; declared for others, herdr refuses the module).
const PREFERENCES_DECLARATIONS: &str = r#"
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
  /** Permissions by app: Managr's own (Accessibility; `needsRelaunch` when
   * a change waits on a fresh start), then each mod's helper app's (what
   * macOS has decided for it; `running` false: not asked right now). */
  export function permissions(): Promise<{ app: string; mod?: string; running: boolean; permissions: { title: string; why: string; status: "allowed" | "denied" | "not_asked" | "unknown"; label: string; settingsUrl: string; needsRelaunch?: boolean }[] }[]>;
  /** Opens a System Settings page (a permission's `settingsUrl`). */
  export function openSystemSettings(url: string): null;
  /** Starts Managr afresh (permissions it reads only at launch). */
  export function relaunchManagr(): null;
"#;

/// What a mod sees of the `managr` module, for editors.
const DECLARATIONS: &str = r#"declare module "managr" {
  /** Managr's colors, as hex strings, for the current appearance. `alert` is for what needs
   * attention (today's date, an event about to start); `quiet` is a badge
   * that isn't urgent, and `onAlert` the text on either. */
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
   * screen). Returns its id. */
  export function openSurface(mod: string, options?: { frame?: Rect; props?: Record<string, any>; key?: string; fit?: boolean | "start" | "end" | "center" }): number;
  /** A value every mod can read (null if unset), kept in memory while
   * Managr runs: for mods that work together, like two app groups sharing
   * a drag. */
  export function shared(key: string): any;
  /** Sets a shared value (null clears it). */
  export function share(key: string, value: any): null;
  /** The order this space's apps were dragged into (bundle ids), as the
   * Rail keeps it; apps not in it go after. */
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
  export type Rect = { x: number; y: number; width: number; height: number };
  /** Running apps that show in the Dock, in launch order. `icon` is a path
   * for `image()`, rendered for 40 pt (appIcon for other sizes); `active` is the app in front; `helper` marks macOS helpers
   * (in /System/Library) that most surfaces leave out. */
  export function apps(): { name: string; bundle: string; icon: string; active: boolean; hidden: boolean; helper: boolean }[];
  /** An app's icon, running or not, as a path for `image()`, rendered for
   * drawing `size` points wide (default 40). Drawn much smaller than it was
   * rendered for, an icon turns jagged. */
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
   * before Managr may control it. */
  export function appleScript(source: string): Promise<string>;
  /** The window the popover is about (for the window preview): its
   * window-server id, title and app, and when the popover opened. */
  /** A browser's tabs (Safari, Chrome and its kin, Arc, Dia, Firefox…),
   * through Apple Events: macOS asks for Automation the first time. Null
   * for an app that isn't a browser Managr knows. */
  export function tabs(bundle: string): Promise<null | { window: number; index: number; title: string; url: string; active: boolean }[]>;
  /** Brings a tab from tabs() (and its window) to the front. */
  export function focusTab(bundle: string, tab: { window: number; index: number }): null;
  /** Which mod the routes (`routes` in the rail's or popover's settings)
   * give an app, by bundle id: a mod name, or null for none. */
  export function route(bundle: string, place: "rail" | "popover"): string | null;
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
  /** Quits Managr. */
  export function quit(): null;
  /** The live signals (things that want you, sent to Managr's bus), most
   * urgent first. A signal with no `app` belongs to no app on the rail. */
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

/// Managr's folder in Application Support (mods you install, mod storage).
pub fn support() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/Managr")
}

/// Your mods: `~/Library/Application Support/Managr/mods/`.
pub fn user_dir() -> PathBuf {
    support().join("mods")
}

/// The built-in mods: the repo's `mods/` for a build run from the repo
/// (so edits reload live), else the copy inside the app.
pub fn builtin_dir() -> PathBuf {
    let exe = std::env::current_exe().ok().map(|e| std::fs::canonicalize(&e).unwrap_or(e));
    let repo = exe.as_ref().and_then(|exe| exe.ancestors().find(|a| a.join("mods").is_dir() && a.join("app").is_dir()).map(|a| a.join("mods")));
    let bundled = exe.as_ref().and_then(|exe| {
        exe.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).map(|a| a.join("Contents/Resources/mods"))
    });
    repo.or(bundled.filter(|d| d.is_dir()))
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../mods"))
}

/// A mod's folder: yours, if you have one by that name (it overrides the
/// built-in), else the built-in one.
/// The size a mod's tile opens at, when its mod.json says (`"tile":
/// { "width", "height" }`); else the tile fits what it draws.
pub fn tile_size(name: &str) -> Option<(f32, f32)> {
    let t = manifest(name).get("tile").cloned()?;
    let n = |k: &str| t.get(k).and_then(|v| v.as_f64()).filter(|v| *v >= 200.).map(|v| v as f32);
    Some((n("width")?, n("height")?))
}

/// What saveModSettings answers when the block changed while being edited.
const CHANGED_UNDER_YOU: &str = "This block changed since you started editing it (a drag, or another edit). Save again to keep yours, or Revert to see the file's.";

/// The mod Preferences is: always the built-in one, so a broken copy of
/// yours can't lock you out of the place you'd fix it.
pub const PREFERENCES: &str = "managr-preferences";

pub fn dir(name: &str) -> PathBuf {
    let mine = user_dir().join(name);
    if !name.is_empty() && name != PREFERENCES && mine.join("mod.json").is_file() {
        return mine;
    }
    builtin_dir().join(name)
}

const DISABLED: &str = "disabled_mods";

/// Whether a mod is on (Preferences › Mods).
pub fn is_enabled(name: &str) -> bool {
    is_fixed(name) || crate::settings::get(name, "enabled").and_then(|v| v.as_bool()) != Some(false)
}

/// Turns a mod on or off; routes are re-read at once.
pub fn set_enabled(name: &str, on: bool) {
    // On is the default: only off is written down.
    crate::settings::set(name, "enabled", if on { serde_json::Value::Null } else { serde_json::Value::Bool(false) });
}

/// A mod's name as a folder in the mods folder: never empty, `.`, `..` or
/// with a `/` (an empty one would be the whole mods folder).
fn plain_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\']);
    if ok { Ok(()) } else { Err(format!("{name:?} isn't a mod's name")) }
}

/// Copies a built-in mod into your mods folder, to work on there (yours
/// wins over the built-in by name), and returns where it went.
pub fn copy_builtin(name: &str) -> Result<PathBuf, String> {
    plain_name(name)?;
    let (src, dst) = (builtin_dir().join(name), user_dir().join(name));
    if dst.exists() {
        return Err(format!("you already have a mod called {name}"));
    }
    copy_dir(&src, &dst).map_err(|e| format!("cannot copy {name}: {e}"))?;
    Ok(dst)
}

/// Moves your copy of a built-in mod to the Trash, so the built-in one
/// shows again.
pub fn drop_copy(name: &str) -> Result<(), String> {
    plain_name(name)?;
    let dir = user_dir().join(name);
    if !dir.join("mod.json").is_file() {
        return Err(format!("you have no copy of {name}"));
    }
    let trash = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".Trash");
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let to = trash.join(format!("{name} (Managr mod {stamp})"));
    std::fs::rename(&dir, &to).map_err(|e| format!("cannot move {name} to the Trash: {e}"))
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Whether a mod is yours (in Application Support) rather than built in.
pub fn is_yours(name: &str) -> bool {
    user_dir().join(name).join("mod.json").is_file()
}

/// Where routes place a mod, in words for people: "In popovers: all other
/// apps", "In the rail and popovers: Music".
pub fn placements(name: &str) -> Vec<String> {
    routes()
        .iter()
        .filter_map(|r| {
            let rail = r.rail.as_deref() == Some(name);
            let popover = r.popover.as_deref() == Some(name);
            let place = match (rail, popover) {
                (true, true) => "In the rail and popovers",
                (true, false) => "In the rail",
                (false, true) => "In popovers",
                (false, false) => return None,
            };
            let apps: Vec<String> = r.matches.iter().map(|m| app_words(m)).collect();
            Some(format!("{place}: {}", apps.join(", ")))
        })
        .collect()
}

/// One route pattern in words: `*` is all other apps, a bundle id is the
/// app's name, a pattern says so.
fn app_words(pattern: &str) -> String {
    if pattern == "*" {
        return "all other apps".into();
    }
    if pattern.contains('*') {
        return format!("apps matching {pattern}");
    }
    crate::pin::app_path(pattern)
        .and_then(|p| std::path::Path::new(&p).file_stem().map(|f| f.to_string_lossy().into_owned()))
        .unwrap_or_else(|| pattern.to_string())
}

/// Every mod's name, yours and built in.
pub fn names() -> Vec<String> {
    // Asked for every frame (routes, the menu bar's tiles): looked up again
    // at most once a second.
    thread_local! {
        static NAMES: std::cell::RefCell<Option<(std::time::Instant, Vec<String>)>> = const { std::cell::RefCell::new(None) };
    }
    if let Some(names) = NAMES.with_borrow(|n| n.as_ref().filter(|(at, _)| at.elapsed() < std::time::Duration::from_secs(1)).map(|(_, v)| v.clone())) {
        return names;
    }
    let mut out: Vec<String> = [user_dir(), builtin_dir()]
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter(|e| e.path().join("mod.json").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out.dedup();
    NAMES.with_borrow_mut(|n| *n = Some((std::time::Instant::now(), out.clone())));
    out
}

/// Where a mod can go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Place {
    Rail,
    Popover,
}

/// A mod's `mod.json`, or null.
fn manifest(name: &str) -> serde_json::Value {
    // Read for nearly every question about a mod, many per frame: from
    // disk at most once a second each (edits still show within a second).
    thread_local! {
        static MANIFESTS: std::cell::RefCell<std::collections::HashMap<String, (std::time::Instant, serde_json::Value)>> = Default::default();
    }
    if let Some(m) = MANIFESTS.with_borrow(|c| c.get(name).filter(|(at, _)| at.elapsed() < std::time::Duration::from_secs(1)).map(|(_, m)| m.clone())) {
        return m;
    }
    let m: serde_json::Value = std::fs::read_to_string(dir(name).join("mod.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    MANIFESTS.with_borrow_mut(|c| c.insert(name.to_string(), (std::time::Instant::now(), m.clone())));
    m
}

/// How a mod's own box looks: `"surface"` in its `mod.json`. Rust draws
/// it (native glass can't come from a script); the mod decides it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// Liquid Glass behind it (where macOS has it), else a solid fill.
    pub glass: bool,
    /// How much of the palette's color lies over the glass, 0 to 1.
    pub tint: f32,
    pub radius: f32,
    /// A thin bright edge.
    pub edge: bool,
    pub shadow: bool,
}

impl Surface {
    fn from(v: &serde_json::Value) -> Option<Surface> {
        let v = v.get("surface")?;
        let d = Surface::default();
        let num = |k: &str, or: f32| v.get(k).and_then(|x| x.as_f64()).map_or(or, |x| x as f32);
        let flag = |k: &str, or: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(or);
        Some(Surface {
            glass: flag("glass", d.glass),
            tint: num("tint", d.tint).clamp(0., 1.),
            radius: num("radius", d.radius).max(0.),
            edge: flag("edge", d.edge),
            shadow: flag("shadow", d.shadow),
        })
    }
}

impl Default for Surface {
    fn default() -> Self {
        Surface { glass: true, tint: 0.2, radius: 12., edge: true, shadow: true }
    }
}

thread_local! {
    /// Surfaces as last read, for a second: they're asked for every frame.
    static SURFACES: std::cell::RefCell<std::collections::HashMap<String, (std::time::Instant, Option<Surface>)>> = Default::default();
}

/// A mod's surface, if it declares one. Read again within a second of an
/// edit, so a changed `mod.json` shows without a restart.
pub fn surface(name: &str) -> Option<Surface> {
    SURFACES.with_borrow_mut(|cache| {
        if let Some((at, s)) = cache.get(name)
            && at.elapsed() < std::time::Duration::from_secs(1)
        {
            return *s;
        }
        // The mod's own surface, then yours from settings.json on top.
        let mut m = manifest(name);
        if let Some(serde_json::Value::Object(mine)) = crate::settings::get(name, "surface") {
            if !m.is_object() {
                m = serde_json::json!({});
            }
            let base = m.as_object_mut().unwrap().entry("surface").or_insert_with(|| serde_json::json!({}));
            if let serde_json::Value::Object(base) = base {
                base.extend(mine);
            }
        }
        let s = Surface::from(&m);
        cache.insert(name.to_string(), (std::time::Instant::now(), s));
        s
    })
}


/// A service: a built-in mod that draws nothing (the window manager), only
/// keeps its settings.
pub fn is_service(name: &str) -> bool {
    manifest(name).get("service").and_then(|x| x.as_bool()).unwrap_or(false)
}

/// Part of Managr: can't be switched off (the window preview, popovers'
/// default content). Hosts and services are fixed too.
pub fn is_fixed(name: &str) -> bool {
    let m = manifest(name);
    ["fixed", "host", "service"].iter().any(|k| m.get(*k).and_then(|x| x.as_bool()).unwrap_or(false))
}

/// Whether a mod is installed (yours or built in).
pub fn exists(name: &str) -> bool {
    dir(name).join("mod.json").is_file()
}

/// What a mod asked Managr itself to do: open Preferences, open a mod as
/// a tile, quit. The rail carries these out.
#[derive(Clone, Debug)]
pub enum Request {
    Preferences,
    OpenTile(String),
    Quit,
}

static REQUESTS: std::sync::Mutex<Vec<Request>> = std::sync::Mutex::new(Vec::new());

fn request(r: Request) {
    REQUESTS.lock().unwrap().push(r);
}

/// What mods asked for since the last time this was asked.
pub fn take_requests() -> Vec<Request> {
    std::mem::take(&mut *REQUESTS.lock().unwrap())
}

/// A host: a mod that's a place others go (the rail, popovers), drawn by
/// Managr. It has a surface but no script, and can't be routed to.
pub fn is_host(name: &str) -> bool {
    manifest(name).get("host").and_then(|x| x.as_bool()).unwrap_or(false)
}

/// The mod spec this Managr implements (mods/README.md). 0.x may break
/// between versions; from 1.0, every 1.x only adds.
pub const SPEC: (u32, u32) = (0, 4);

/// A spec version, "0.1" → (0, 1).
fn parse_spec(v: &str) -> Option<(u32, u32)> {
    let (major, minor) = v.trim().split_once('.').unwrap_or((v.trim(), "0"));
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The spec a mod was written for, when it's newer than this Managr's:
/// it may use something not here yet.
pub fn newer_spec(name: &str) -> Option<String> {
    let v = manifest(name).get("spec")?.as_str()?.to_string();
    (parse_spec(&v)? > SPEC).then_some(v)
}

/// A tile's mod, from its window title ("Managr · Desk" → "desk"): the
/// mod whose `mod.json` title matches, else none.
pub fn by_tile_title(window_title: &str) -> Option<String> {
    let title = window_title.strip_prefix("Managr · ")?;
    names().into_iter().find(|name| manifest(name).get("title").and_then(|x| x.as_str()) == Some(title))
}

/// A mod's icon (`"icon"` in its `mod.json`: a Lucide icon name).
pub fn icon(name: &str) -> Option<String> {
    manifest(name).get("icon")?.as_str().map(String::from)
}

/// A mod's title, from its `mod.json`.
pub fn title(name: &str) -> Option<String> {
    manifest(name).get("title")?.as_str().map(String::from)
}

/// A mod made of others, stacked top to bottom (`"stack"` in its
/// `mod.json`): each runs on its own, with its own permissions and props.
/// `herdr:<mod>` names one of herdr-app's mods.
pub fn stack(name: &str) -> Option<Vec<String>> {
    stack_of(&manifest(name))
}

fn stack_of(m: &serde_json::Value) -> Option<Vec<String>> {
    let list: Vec<String> = m.get("stack")?.as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect();
    (!list.is_empty()).then_some(list)
}

/// Mods to offer as "Open <title>" (`"launch": true`), as (name, title).
pub fn launchable() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = names()
        .into_iter()
        .filter_map(|name| {
            let m = manifest(&name);
            // Preferences has its own place (the menu's Preferences…).
            (m.get("launch").and_then(|x| x.as_bool()) == Some(true) && is_enabled(&name) && name != PREFERENCES)
                .then(|| (name.clone(), m.get("title").and_then(|x| x.as_str()).unwrap_or(&name).to_string()))
        })
        .collect();
    out.sort();
    out
}

/// One route: which apps, and the mod for each place it names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Route {
    pub matches: Vec<String>,
    pub rail: Option<String>,
    pub popover: Option<String>,
}

impl Route {
    fn get(&self, place: Place) -> Option<&str> {
        match place {
            Place::Rail => self.rail.as_deref(),
            Place::Popover => self.popover.as_deref(),
        }
    }

    /// Whether it's for an app, by any of the app's names.
    pub fn is_for(&self, names: &[&str]) -> bool {
        self.matches.iter().any(|m| names.iter().any(|n| glob(m, n)))
    }
}

/// The routes, in order, from `routes.json`'s text.
pub fn parse_routes(text: &str) -> Vec<Route> {
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(text) else {
        eprintln!("managr: routes.json isn't a list");
        return Vec::new();
    };
    list.iter()
        .map(|r| {
            let matches = match &r["match"] {
                serde_json::Value::String(one) => vec![one.clone()],
                v => v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(),
            };
            let place = |k: &str| r.get(k).and_then(|x| x.as_str()).map(String::from);
            Route { matches, rail: place("rail"), popover: place("popover") }
        })
        .collect()
}

/// The mod for an app in a place, from the first route that matches and
/// names that place. None for no mod (the icon; the window list).
pub fn pick(routes: &[Route], names: &[&str], place: Place) -> Option<String> {
    let chosen = routes.iter().find(|r| r.get(place).is_some() && r.is_for(names))?.get(place)?;
    (!matches!(chosen, "none" | "icon")).then(|| chosen.to_string())
}

/// `*` matches any run of characters; case doesn't matter.
pub fn glob(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.to_lowercase(), text.to_lowercase());
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == t;
    }
    let mut rest = t.as_str();
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            let Some(r) = rest.strip_prefix(part) else { return false };
            rest = r;
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            let Some(at) = rest.find(part) else { return false };
            rest = &rest[at + part.len()..];
        }
    }
    true
}

/// A host's routes, from its settings (`routes`: a list of
/// `{ "match": [...], "mod": "music" }`, first match wins; "none" is the
/// place's default). The defaults are in the host's mod.json.
fn host_routes(host: &str, place: Place) -> Vec<Route> {
    let schema = manifest(host).get("settings").cloned().unwrap_or_default();
    let values = crate::settings::values(host, &schema);
    let Some(list) = values.get("routes").and_then(|r| r.as_array()) else { return Vec::new() };
    list.iter()
        .filter_map(|r| {
            let matches: Vec<String> = match r.get("match")? {
                serde_json::Value::String(one) => vec![one.clone()],
                v => v.as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            };
            let chosen = r.get("mod").and_then(|m| m.as_str()).unwrap_or("none").to_string();
            let (rail, popover) = match place {
                Place::Rail => (Some(chosen), None),
                Place::Popover => (None, Some(chosen)),
            };
            Some(Route { matches, rail, popover })
        })
        .collect()
}

/// The rail's and popovers' routes, with switched-off mods left out (those
/// apps fall through to the routes below).
fn routes() -> Vec<Route> {
    let mut list: Vec<Route> = host_routes("rail", Place::Rail).into_iter().chain(host_routes("popover", Place::Popover)).collect();
    let off = |m: &mut Option<String>| {
        if m.as_ref().is_some_and(|m| !is_enabled(m)) {
            *m = None;
        }
    };
    for r in list.iter_mut() {
        off(&mut r.rail);
        off(&mut r.popover);
    }
    list
}

/// Routes lived in ~/.config/managr/routes.json before mod spec 0.2: moved
/// into the rail's and popovers' settings once (yours first, then the
/// defaults), the file renamed routes.json.moved. Switched-off mods too.
pub fn migrate() {
    // Beside settings.json (in ~/.config/managr; a test's scratch folder).
    let old = crate::settings::path().with_file_name("routes.json");
    if let Ok(text) = std::fs::read_to_string(&old) {
        let mut moved = true;
        for (host, place) in [("rail", Place::Rail), ("popover", Place::Popover)] {
            if crate::settings::get(host, "routes").is_some() {
                continue;
            }
            let mut list: Vec<serde_json::Value> = parse_routes(&text)
                .into_iter()
                .filter_map(|r| r.get(place).map(|m| serde_json::json!({ "match": r.matches, "mod": if m == "icon" { "none" } else { m } })))
                .collect();
            let defaults = manifest(host).get("settings").and_then(|s| s.get("routes")).and_then(|r| r.get("default")).and_then(|d| d.as_array()).cloned().unwrap_or_default();
            list.extend(defaults);
            moved &= crate::settings::try_set(host, "routes", serde_json::Value::Array(list)).is_ok();
        }
        // The old file goes only once its routes are safely saved.
        if moved {
            let _ = std::fs::rename(&old, old.with_extension("json.moved"));
        }
    }
    let off = crate::state::get_strings(DISABLED);
    if !off.is_empty() && off.iter().all(|name| crate::settings::try_set(name, "enabled", serde_json::Value::Bool(false)).is_ok()) {
        crate::state::set(DISABLED, serde_json::Value::Null);
    }
}

/// The mod for an app in a place, by its bundle id: apps are always named
/// by bundle id in settings (names are ambiguous and localized).
pub fn for_app(bundle: &str, place: Place) -> Option<String> {
    pick(&routes(), &[bundle], place)
}

/// What a commented-out setting shows: its example when it has one (null,
/// an empty list or a short default says little about what a setting
/// takes), else its default.
fn shown_value(field: &serde_json::Value) -> &serde_json::Value {
    field.get("example").or_else(|| field.get("default")).unwrap_or(&serde_json::Value::Null)
}

/// A mod's block for the editor, as it is in settings.json (comments and
/// all), with each setting it declares but you haven't written yet added as
/// a commented-out line at its default, its description above it.
/// Uncomment one to set it. A mod with no block yet gets all of them.
pub fn settings_document(name: &str) -> String {
    let schema = manifest(name).get("settings").and_then(|x| x.as_object()).cloned().unwrap_or_default();
    let mine = crate::settings::get_block(name);
    let wrap = |text: &str| -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            if lines.last().unwrap().len() + word.len() > 72 && !lines.last().unwrap().is_empty() {
                lines.push(String::new());
            }
            let l = lines.last_mut().unwrap();
            if !l.is_empty() {
                l.push(' ');
            }
            l.push_str(word);
        }
        lines.into_iter().filter(|l| !l.is_empty()).map(|l| format!("  // {l}")).collect()
    };
    let about = |field: &serde_json::Value| -> Vec<String> {
        let mut about = field.get("title").and_then(|x| x.as_str()).unwrap_or("").trim_end_matches('.').to_string();
        if let Some(opts) = field.get("options").and_then(|x| x.as_array()) {
            let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
            about = format!("{about}. One of {}", opts.join(", "));
        }
        if let Some(unit) = field.get("unit").and_then(|x| x.as_str()) {
            about = format!("{about}. In {unit}");
        }
        if about.is_empty() {
            return Vec::new();
        }
        wrap(&format!("{about}."))
    };
    // `"key": value,` at the block's depth, commented out or not.
    let entry = |key: &str, v: &serde_json::Value, commented: bool| -> String {
        let text = format!("\"{key}\": {},", crate::settings::layout(v, 1, true));
        text.lines()
            .map(|l| if commented { format!("  // {l}") } else { format!("  {l}") })
            .collect::<Vec<_>>()
            .join("\n")
    };
    // Already in the block as a comment (from an earlier save): not again.
    // Settings already in the block as comments (from an earlier save),
    // however they're spaced: not added again.
    let commented: Vec<String> = crate::settings::block_text(name)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix("//"))
        .filter_map(|l| l.trim_start().strip_prefix('"'))
        .filter_map(|l| l.split_once('"').filter(|(_, after)| after.trim_start().starts_with(':')).map(|(k, _)| k.to_string()))
        .collect();
    let missing: Vec<String> = schema
        .iter()
        .filter(|(key, _)| !mine.contains_key(*key) && !commented.contains(key))
        .map(|(key, field)| {
            let mut block = about(field);
            block.push(entry(key, shown_value(field), true));
            block.join("\n")
        })
        .collect();
    // Written before: as it is, the missing ones added before its closing
    // brace (after a comma, so uncommenting one can't break it).
    if let Some(text) = crate::settings::block_text(name) {
        // A setting you've set with no comment above it gets its
        // description, so what it takes is never a guess.
        // Keys are found in the text with comments blanked out (so a
        // commented line or a /* */ block never counts), at the block's own
        // indentation (its first line's), whatever that is.
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        let mut plain: Vec<String> = crate::settings::strip_jsonc(&text).lines().map(String::from).collect();
        let indent = plain.iter().skip(1).find(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).unwrap_or(2);
        let mut i = 0;
        while i < lines.len() {
            let line = plain.get(i).cloned().unwrap_or_default();
            let lead = line.len() - line.trim_start().len();
            let key = (lead == indent)
                .then(|| line.trim_start().strip_prefix('"'))
                .flatten()
                .and_then(|rest| rest.split_once('"'))
                .filter(|(_, after)| after.trim_start().starts_with(':'))
                .map(|(k, _)| k.to_string());
            if let Some(key) = key
                && let Some(field) = schema.get(&key)
            {
                let above = lines[..i].iter().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim_start().starts_with("//")).unwrap_or(false);
                if !above {
                    let mut doc = about(field);
                    // Space it from the setting before, as generated ones are.
                    if i > 1 && !lines[i - 1].trim().is_empty() {
                        doc.insert(0, String::new());
                    }
                    let n = doc.len();
                    plain.splice(i..i, doc.iter().map(|_| String::new()));
                    lines.splice(i..i, doc);
                    i += n;
                }
            }
            i += 1;
        }
        let text = lines.join("\n");
        if missing.is_empty() {
            return format!("{text}\n");
        }
        // Counted in characters throughout: blanking comments keeps each
        // character's place, not each byte's (an "é" in a comment).
        let chars: Vec<char> = text.chars().collect();
        // Comments blanked, commas kept: a trailing comma already there
        // counts (blanked too, a second one went in after it).
        let blank: Vec<char> = crate::settings::strip_comments(&text).chars().collect();
        let Some(close) = blank.iter().rposition(|c| *c == '}') else { return format!("{text}\n") };
        let last = blank[..close].iter().rposition(|c| !c.is_whitespace());
        // The comma goes right after the last value, before any comment
        // that trails it on its line.
        let needs_comma = last.is_some_and(|i| !matches!(blank[i], '{' | ','));
        let head: String = match last {
            Some(i) if needs_comma => {
                let after: String = chars[i + 1..close].iter().collect();
                format!("{},{}", chars[..=i].iter().collect::<String>(), after.trim_end())
            }
            _ => chars[..close].iter().collect::<String>().trim_end().to_string(),
        };
        return format!("{head}\n\n{}\n}}\n", missing.join("\n\n"));
    }
    let mut parts = Vec::new();
    for (key, field) in &schema {
        let mut block = about(field);
        block.push(entry(key, shown_value(field), true));
        parts.push(block.join("\n"));
    }
    if parts.is_empty() {
        return "{\n  // This mod has no settings.\n}\n".into();
    }
    format!("{{\n{}\n}}\n", parts.join("\n\n"))
}

/// The runtime, made once; mods share it.
pub struct Mods {
    runtime: Option<Rc<ShellRuntime>>,
    /// One per loaded mod: reloads it when its files change.
    watchers: std::collections::HashMap<String, herdr_shell::Watcher>,
    roots: std::collections::HashMap<String, gpui::Entity<herdr_shell::ShellRoot>>,
    props: std::collections::HashMap<String, std::rc::Rc<std::cell::RefCell<serde_json::Value>>>,
}

impl Mods {
    pub fn new(cx: &mut App) -> Self {
        herdr_shell::init(cx);
        apply_theme(cx);
        // One runtime per process, shared by the rail, popovers and surfaces:
        // the first Mods makes it.
        thread_local! {
            static RUNTIME: std::cell::RefCell<Option<Rc<ShellRuntime>>> = const { std::cell::RefCell::new(None) };
        }
        let runtime = RUNTIME.with_borrow(|r| r.clone()).or_else(|| {
            let made = ShellRuntime::new_with_components(cx, crate::embed::components()).map_err(|e| eprintln!("managr: mods are off: {e:#}")).ok();
            RUNTIME.set(made.clone());
            made
        });
        Mods { runtime, watchers: Default::default(), roots: Default::default(), props: Default::default() }
    }

    /// Loads a mod folder as a view to put in the window.
    /// Loads a mod as a view, kept as `key` (one mod can be loaded
    /// once per place), told where it is through `props`.
    pub fn load(&mut self, name: &str, key: &str, props: serde_json::Value, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let cell = std::rc::Rc::new(std::cell::RefCell::new(props));
        self.props.insert(key.to_string(), cell.clone());
        if let Some(v) = newer_spec(name) {
            eprintln!("managr: mod {name} is written for spec {v}, newer than this Managr's {}.{}", SPEC.0, SPEC.1);
        }
        let policy = policy(name, key, cell).map_err(|e| e.to_string())?;
        self.load_from(key, dir(name), policy, window, cx)
    }

    /// Makes a loaded mod fill its host instead of fitting its content.
    pub fn fill(&self, key: &str, cx: &mut App) {
        if let Some(root) = self.roots.get(key) {
            root.update(cx, |r, cx| r.set_fit_content(false, cx));
        }
    }

    /// Tells a loaded mod it's somewhere else or another size, and redraws
    /// it. False if it isn't loaded.
    pub fn set_props(&mut self, key: &str, props: serde_json::Value, cx: &mut App) -> bool {
        let Some(cell) = self.props.get(key) else { return false };
        if *cell.borrow() != props {
            *cell.borrow_mut() = props;
            self.refresh(key, cx);
        }
        true
    }

    /// Loads one of herdr-app's own mods (`~/.config/herdr-app/mods/<name>`),
    /// with Managr standing in for herdr's module. Kept as `herdr:<name>`.
    pub fn load_herdr_mod(&mut self, name: &str, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let dir = crate::herdr_compat::mod_dir(name).ok_or_else(|| format!("herdr's mod {name} isn't installed"))?;
        let store = support().join("storage").join(format!("herdr-{name}.json"));
        let _ = std::fs::create_dir_all(store.parent().unwrap_or(&support()));
        let policy = Policy::new()
            .with_application(format!("managr.herdr.{name}"))
            .with_capabilities(Capabilities::new().read_roots([dir.clone(), crate::herdr_compat::home()]).storage(true))
            .with_shared_storage_path(store)
            .with_host_module(crate::herdr_compat::module())
            .map_err(|e| e.to_string())?;
        self.load_from(&format!("herdr:{name}"), dir, policy, window, cx)
    }

    fn load_from(&mut self, name: &str, dir: PathBuf, policy: Policy, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let runtime = self.runtime.as_ref().ok_or("mods are off")?;
        herdr_shell::policy::set_default(policy);
        let root = runtime.try_load(dir, window, cx).map_err(|e| format!("{e:#}"))?;
        // As tall as the mod draws, not the size of its parent: a popover
        // grows to fit what's in it.
        root.update(cx, |r, cx| r.set_fit_content(true, cx));
        // Edits show up without restarting, as with herdr's mods.
        match runtime.watch(&root, window, cx) {
            // One per loaded copy: loading it again replaces its watcher.
            Ok(watcher) => {
                self.watchers.insert(name.to_string(), watcher);
            }
            Err(e) => eprintln!("managr: mod {name} won't reload on edits: {e:#}"),
        }
        self.roots.insert(name.to_string(), root.clone());
        Ok(root.into())
    }

    /// Draws every loaded mod again (the appearance changed: theme() reads
    /// the other palette).
    pub fn refresh_all(&self, cx: &mut App) {
        for name in self.roots.keys() {
            self.refresh(name, cx);
        }
    }

    /// Draws a mod again, for when what it reads from Managr changed.
    pub fn refresh(&self, name: &str, cx: &mut App) {
        if let (Some(runtime), Some(root)) = (&self.runtime, self.roots.get(name)) {
            let _ = runtime.refresh(root, cx);
        }
    }
}

/// What a mod may do: read its own folder, keep its own storage, and use
/// the `managr` module. No network, no running programs.
fn policy(name: &str, key: &str, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> Result<Policy, HostError> {
    let store = support().join("storage").join(format!("{}.json", key.replace(':', "-")));
    if let Some(parent) = store.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    Policy::new()
        .with_application(format!("managr.{}", key.replace(':', ".")))
        .with_capabilities(Capabilities::new().read_roots([dir(name)]).storage(true))
        .with_shared_storage_path(store)
        .with_host_module(module("managr", name.to_string(), props.clone()))?
        // Mods written when Managr was Sidestep import "sidestep".
        .with_host_module(module("sidestep", name.to_string(), props))
}

fn module(id: &str, name: String, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> HostModule {
    // Preferences' functions (other mods' settings, switches, copies,
    // relaunching) are only Preferences': any other mod could misuse them.
    let preferences = name == PREFERENCES;
    let m = HostModule::new(id)
        .function("props", move |_| Ok(json_to_host(&props.borrow())))
        // This mod's settings: its schema's defaults, then what you set in
        // settings.json.
        .function("settings", {
            let name = name.clone();
            move |a| {
                // Its own block, or another mod's (`settings("windows")`), with
                // that mod's defaults filled in.
                let block = match a.get(0) {
                    Some(HostValue::Str(b)) => b.clone(),
                    _ => name.clone(),
                };
                let schema = manifest(&block).get("settings").cloned().unwrap_or_default();
                Ok(json_to_host(&serde_json::Value::Object(crate::settings::values(&block, &schema))))
            }
        })
        .function("setSetting", {
            let name = name.clone();
            move |a| {
                let key = a.string(0)?.to_owned();
                let value = host_to_json(a.value(1)?);
                let block = match a.get(2) {
                    Some(HostValue::Str(b)) => b.clone(),
                    _ => name.clone(),
                };
                if block != name && !may_write(&name, &block) {
                    return Err(HostError::new(format!("{name} may not write {block}'s settings: add \"{block}\" to \"writes\" in its mod.json")));
                }
                crate::settings::try_set(&block, &key, value).map_err(HostError::new)?;
                Ok(HostValue::Null)
            }
        })
        // Window controls, for title bar mods. Closing waits for the current
        // event to finish: the window can't go away under its own handler.
        .function("closeWindow", |_| {
            herdr_shell::with_current(|window, cx| {
                crate::surface::forget_window(window.window_handle().window_id().as_u64());
                window.defer(cx, |window, _| window.remove_window())
            });
            Ok(HostValue::Null)
        })
        .function("openPreferences", |_| {
            request(Request::Preferences);
            Ok(HostValue::Null)
        })
        // The mods that open as tiles (on), and opening one.
        .function("tiles", |_| {
            let list: Vec<serde_json::Value> = launchable()
                .into_iter()
                .filter(|(n, _)| is_enabled(n))
                .map(|(name, title)| serde_json::json!({ "name": name, "title": title }))
                .collect();
            Ok(json_to_host(&serde_json::Value::Array(list)))
        })
        .function("openTile", |a| {
            request(Request::OpenTile(a.string(0)?.to_owned()));
            Ok(HostValue::Null)
        })
        .function("quit", |_| {
            request(Request::Quit);
            Ok(HostValue::Null)
        })
        // The signal bus.
        .function("signals", |_| Ok(json_to_host(&serde_json::Value::Array(crate::bus::live()))))
        .function("openSignal", |a| {
            crate::bus::act(a.string(0)?, a.string(1)?);
            Ok(HostValue::Null)
        })
        .function("dismissSignal", |a| {
            crate::bus::send(&serde_json::json!({ "op": "dismiss", "source": a.string(0)?, "id": a.string(1)? }));
            Ok(HostValue::Null)
        })
        .function("screens", |_| {
            let rect = |(x, y, w, h): (f64, f64, f64, f64)| HostObject::new().field("x", x).field("y", y).field("width", w).field("height", h);
            let list: Vec<HostValue> = crate::pin::screens()
                .into_iter()
                .map(|s| HostObject::new().field("frame", rect(s.frame)).field("visible", rect(s.visible)).field("main", s.main).into())
                .collect();
            Ok(HostValue::Array(list))
        })
        .function("pointer", |_| {
            let (x, y, buttons) = crate::pin::pointer();
            Ok(HostObject::new().field("x", x).field("y", y).field("buttons", buttons as f64).into())
        })
        .function("openSurface", |a| {
            let name = a.string(0)?.to_owned();
            if !exists(&name) {
                return Err(HostError::new(format!("there's no mod called {name}")));
            }
            let mut options = crate::surface::Options::default();
            if let Some(o) = a.get(1) {
                if let Some(r) = o.get("frame") {
                    let n = |k: &str| r.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("frame needs a number {k}")));
                    options.frame = Some((n("x")?, n("y")?, n("width")?, n("height")?));
                }
                if let Some(serde_json::Value::Object(p)) = o.get("props").map(host_to_json) {
                    options.props = p;
                }
                options.key = o.get("key").and_then(|k| k.as_str()).map(String::from);
                options.fit = match o.get("fit") {
                    Some(f) if f.as_bool() == Some(true) || f.as_str() == Some("start") => Some(crate::surface::Fit::Start),
                    Some(f) if f.as_str() == Some("end") => Some(crate::surface::Fit::End),
                    Some(f) if f.as_str() == Some("center") => Some(crate::surface::Fit::Center),
                    _ => None,
                };
            }
            let id = crate::surface::next_id();
            // After the current event: a window can't open inside another's
            // handler without GPUI missing its first size.
            herdr_shell::with_current_app(|cx| cx.defer(move |cx| crate::surface::open(name, options, id, cx)));
            Ok(HostValue::Number(id as f64))
        })
        .function("closeSurface", |a| {
            let id = a.number(0)? as u64;
            herdr_shell::with_current_app(|cx| cx.defer(move |cx| crate::surface::close(id, cx)));
            Ok(HostValue::Null)
        })
        .function("setFrame", |a| {
            let r = a.value(0)?;
            let n = |k: &str| r.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("setFrame needs a number {k}")));
            let (x, y, w, h) = (n("x")?, n("y")?, n("width")?, n("height")?);
            herdr_shell::with_current(|window, cx| {
                if let Some(native) = crate::pin::native(window) {
                    // Outside GPUI's update, or GPUI misses the new size;
                    // only while the window's still open (it may close first).
                    let handle = window.window_handle();
                    cx.spawn(async move |cx| {
                        if handle.update(cx, |_, _, _| ()).is_ok() {
                            crate::pin::set_frame_in(native, x, y, w, h);
                        }
                    })
                    .detach();
                }
            });
            Ok(HostValue::Null)
        })
        .function("surface", |a| {
            Ok(match surface(a.string(0)?) {
                Some(s) => HostObject::new()
                    .field("glass", s.glass)
                    .field("tint", s.tint as f64)
                    .field("radius", s.radius as f64)
                    .field("edge", s.edge)
                    .field("shadow", s.shadow)
                    .into(),
                None => HostValue::Null,
            })
        })
        .function("frontWindow", |a| {
            Ok(match crate::pin::front_window_of(a.number(0)? as i32) {
                Some(id) => HostValue::from(id as f64),
                None => HostValue::Null,
            })
        })
        .function("setVisible", |a| {
            let on = a.boolean(0)?;
            herdr_shell::with_current(|window, _| crate::pin::set_visible(window, on));
            Ok(HostValue::Null)
        })
        .function("ignoreMouse", |a| {
            let through = a.boolean(0)?;
            herdr_shell::with_current(|window, _| crate::pin::set_click_through(window, through));
            Ok(HostValue::Null)
        })
        .function("apps", |_| {
            let list: Vec<HostValue> = crate::pin::running()
                .into_iter()
                .map(|a| {
                    HostObject::new()
                        .field("name", a.name)
                        .field("icon", crate::icons::asset_path(&a.bundle, 40.))
                        .field("helper", crate::pin::is_system_helper(&a.bundle))
                        .field("bundle", a.bundle)
                        .field("active", a.active)
                        .field("hidden", a.hidden)
                        .into()
                })
                .collect();
            Ok(HostValue::Array(list))
        })
        // Null when the app has no icon to show (draw its initials instead).
        .function("appIcon", |a| {
            let points = a.number(1).unwrap_or(40.);
            let path = crate::icons::asset_path(a.string(0)?, points);
            Ok(if crate::icons::asset(&path).is_some() { HostValue::Str(path) } else { HostValue::Null })
        })
        .function("tileOf", |a| {
            let title = a.string(0)?;
            Ok(match by_tile_title(title) {
                Some(name) => json_to_host(&serde_json::json!({
                    "name": name,
                    "title": title.strip_prefix("Managr · ").unwrap_or(title),
                    "icon": icon(&name).filter(|i| crate::assets::has_icon(i)).unwrap_or_else(|| "app-window".into()),
                })),
                None => HostValue::Null,
            })
        })
        .function("closeTile", |a| {
            let pid = a.number(0)? as i64;
            let _ = std::process::Command::new("kill").arg(pid.to_string()).spawn();
            Ok(HostValue::Null)
        })
        .function("agents", |_| Ok(json_to_host(&serde_json::Value::Array(crate::agents::latest().iter().map(|a| a.to_json()).collect()))))
        .function("asksWaiting", |_| Ok(HostValue::Bool(crate::herdr_compat::mod_dir("asks").is_some() && crate::herdr_compat::asks_waiting())))
        .function("focusPane", |a| {
            let terminal = a.string(0)?.to_owned();
            let _ = std::process::Command::new("herdr-app").args(["do", "pane.focus", "--terminal", &terminal]).spawn();
            let _ = std::process::Command::new("open").args(["-a", "Herdr"]).spawn();
            Ok(HostValue::Null)
        })
        .async_function("dockBadges", |_| {
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::dock::badges());
            });
            Ok(async move {
                let list = rx.recv().await.map_err(|_| HostError::new("the Dock read was lost"))?.map_err(HostError::new)?;
                Ok(HostValue::Array(list.into_iter().map(|(name, badge)| HostObject::new().field("name", name).field("badge", badge).into()).collect()))
            })
        })
        .function("activateApp", |a| {
            // `open` sends the reopen event, so an app with no windows opens one.
            let _ = std::process::Command::new("open").args(["-b", a.string(0)?]).spawn();
            Ok(HostValue::Null)
        })
        .function("appName", |a| Ok(HostValue::Str(crate::pinned::app(a.string(0)?).name)))
        .function("revealApp", |a| {
            if let Some(path) = crate::pin::app_path(a.string(0)?) {
                let _ = std::process::Command::new("open").args(["-R", &path]).spawn();
            }
            Ok(HostValue::Null)
        })
        .function("hideApp", |a| {
            crate::pin::app_command(a.string(0)?, crate::pin::AppCommand::Hide);
            Ok(HostValue::Null)
        })
        .function("quitApp", |a| {
            crate::pin::app_command(a.string(0)?, crate::pin::AppCommand::Quit);
            Ok(HostValue::Null)
        })
        .function("spaces", |_| {
            Ok(match crate::wm::latest() {
                Some(list) => json_to_host(&serde_json::to_value(list).unwrap_or_default()),
                None => HostValue::Null,
            })
        })
        .function("shared", |a| {
            let key = a.string(0)?;
            Ok(SHARED.with_borrow(|m| m.get(key).map(json_to_host)).unwrap_or(HostValue::Null))
        })
        .function("share", |a| {
            let key = a.string(0)?.to_owned();
            let value = host_to_json(a.value(1)?);
            SHARED.with_borrow_mut(|m| if value.is_null() { m.remove(&key) } else { m.insert(key, value) });
            Ok(HostValue::Null)
        })
        .function("appOrder", |_| Ok(json_to_host(&serde_json::json!(crate::order::load()))))
        .function("setAppOrder", |a| {
            let list: Vec<String> = match host_to_json(a.value(0)?) {
                serde_json::Value::Array(l) => l.into_iter().filter_map(|v| v.as_str().map(String::from)).collect(),
                _ => return Err(HostError::new("setAppOrder takes a list of bundle ids")),
            };
            crate::order::save(&list);
            Ok(HostValue::Null)
        })
        .function("modTitle", |a| {
            let name = a.string(0)?;
            Ok(HostValue::Str(title(name).unwrap_or_else(|| name.to_string())))
        })
        .function("openSurfaceKey", |a| Ok(crate::surface::open_under(a.string(0)?).map(HostValue::Str).unwrap_or(HostValue::Null)))
        .function("hasIcon", |a| Ok(HostValue::Bool(crate::assets::has_icon(a.string(0)?))))
        .function("lastSpaces", |_| Ok(json_to_host(&crate::state::get("last_space").unwrap_or_else(|| serde_json::json!({})))))
        .function("setGaps", |a| {
            let n = |i: usize| -> Result<u32, HostError> { Ok(a.number(i)?.max(0.).round() as u32) };
            crate::spaces::set_rail_gap(n(0)?, n(1)?, n(2)?);
            Ok(HostValue::Null)
        })
        .function("windowEngineStatus", |_| Ok(crate::background::wm_status().map(HostValue::Str).unwrap_or(HostValue::Null)))
        .function("managed", |_| Ok(HostValue::Bool(crate::wm::managed_now())))
        .function("setManaged", |a| {
            crate::wm::set_managed(a.boolean(0)?);
            Ok(HostValue::Null)
        })
        .function("switchSpace", |a| {
            let index = a.number(0)? as usize;
            crate::wm::command(rift_client::RiftCommand::Layout(rift_client::LayoutCommand::SwitchToWorkspace(index)));
            Ok(HostValue::Null)
        })
        .function("moveWindowToSpace", |a| {
            let (server_id, index) = (a.number(0)? as u32, a.number(1)? as usize);
            crate::wm::command(rift_client::RiftCommand::Layout(rift_client::LayoutCommand::MoveWindowToWorkspace {
                workspace: rift_client::WorkspaceSelector::Index(index),
                follow: false,
                window_id: Some(server_id),
            }));
            Ok(HostValue::Null)
        })
        .function("focusWindow", |a| {
            // A window from spaces(): its id ({pid, idx}) and server id.
            let w = a.value(0)?;
            let id = w.get("id").ok_or_else(|| HostError::new("focusWindow needs a window from spaces()"))?;
            let n = |k: &str| id.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("the window's id needs {k}")));
            let window_id = rift_client::WindowId { pid: n("pid")? as i32, idx: n("idx")? as u32 };
            let window_server_id = w.get("window_server_id").and_then(|v| v.as_number()).map(|v| v as u32);
            crate::wm::command(rift_client::RiftCommand::Reactor(rift_client::ReactorCommand::FocusWindow { window_id, window_server_id }));
            Ok(HostValue::Null)
        })
        .function("moveWindow", |_| {
            herdr_shell::with_current(|window, _| window.start_window_move());
            Ok(HostValue::Null)
        })
        .function("theme", |_| {
            let p = palette::p();
            Ok(HostObject::new()
                .field("dark", p.dark)
                .field("rail", hex(p.rail))
                .field("column", hex(p.column))
                .field("fg", hex(p.fg))
                .field("muted", hex(p.muted))
                .field("dim", hex(p.dim))
                .field("border", hex(p.border))
                .field("tile", hex(crate::ui::tile_current()))
                .field("alert", format!("#{:06x}", crate::ui::ALERT))
                .field("quiet", format!("#{:06x}", crate::ui::QUIET_BADGE))
                .field("onAlert", "#ffffff")
                .into())
        })
        // What macOS asks permission for runs in the mod's own helper app
        // (broker.rs), so the permission is the mod's, not Managr's.
        .async_function("appleScript", {
            let name = name.clone();
            move |a| {
            let source = a.string(0)?.to_owned();
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                let got = crate::broker::call(&who, serde_json::json!({ "op": "appleScript", "source": source }))
                    .map(|v| v.as_str().unwrap_or_default().to_string());
                let _ = tx.send_blocking(got);
            });
            Ok(async move {
                let text = rx.recv().await.map_err(|_| HostError::new("the script was lost"))?.map_err(HostError::new)?;
                Ok(HostValue::from(text))
            })
        }})
        // Which mod the routes (the rail's or popover's `routes` setting)
        // give an app, skipping switched-off mods; null for none.
        .function("route", |a| {
            let place = match a.string(1)? {
                "rail" => Place::Rail,
                "popover" => Place::Popover,
                other => return Err(HostError::new(format!("route: no place {other:?} (rail or popover)"))),
            };
            Ok(for_app(a.string(0)?, place).map(HostValue::Str).unwrap_or(HostValue::Null))
        })
        // A browser's tabs, through Apple Events (asks for Automation the
        // first time); null for an app that isn't a browser Managr knows.
        .async_function("tabs", {
            let name = name.clone();
            move |a| {
            let bundle = a.string(0)?.to_owned();
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                // Not a browser Managr knows: no need to start a helper.
                let got = if crate::tabs::is_browser(&bundle) { crate::broker::call(&who, serde_json::json!({ "op": "tabs", "bundle": bundle })) } else { Ok(serde_json::Value::Null) };
                let _ = tx.send_blocking(got);
            });
            Ok(async move {
                let got = rx.recv().await.map_err(|_| HostError::new("the tab read was lost"))?.map_err(HostError::new)?;
                Ok(json_to_host(&got))
            })
        }})
        .function("focusTab", {
            let name = name.clone();
            move |a| {
            let bundle = a.string(0)?.to_owned();
            let t = a.value(1)?;
            let n = |k: &str| t.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("focusTab needs a tab with {k}")));
            let request = serde_json::json!({ "op": "focusTab", "bundle": bundle, "window": n("window")?, "index": n("index")? });
            let who = name.clone();
            std::thread::spawn(move || {
                if let Err(e) = crate::broker::call(&who, request) {
                    eprintln!("managr: {who} cannot show the tab: {e}");
                }
            });
            Ok(HostValue::Null)
        }})
        .async_function("windowImage", {
            let name = name.clone();
            move |a| {
            let (id, max_width) = (a.number(0)? as u32, a.number(1)?);
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                // Taken by the mod's helper, kept here for the mod to draw.
                let got = crate::broker::call(&who, serde_json::json!({ "op": "windowImage", "id": id, "maxWidth": max_width })).and_then(|v| {
                    let file = std::path::PathBuf::from(v.as_str().unwrap_or_default());
                    let png = std::fs::read(&file).map_err(|e| e.to_string());
                    let _ = std::fs::remove_file(&file);
                    crate::capture::keep(id, png?)
                });
                let _ = tx.send_blocking(got);
            });
            Ok(async move {
                let shot = rx.recv().await.map_err(|_| HostError::new("the capture was lost"))?.map_err(HostError::new)?;
                Ok(HostObject::new()
                    .field("path", shot.path)
                    .field("width", shot.width as f64)
                    .field("height", shot.height as f64)
                    .into())
            })
        }})
        .async_function("events", {
            let name = name.clone();
            move |a| {
            let (from, to) = (a.number(0)?, a.number(1)?);
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::broker::call(&who, serde_json::json!({ "op": "events", "from": from, "to": to })));
            });
            Ok(async move {
                let list = rx.recv().await.map_err(|_| HostError::new("the calendar read was lost"))?.map_err(HostError::new)?;
                Ok(json_to_host(&list))
            })
        }});
    let m = if preferences { preferences_functions(m) } else { m };
    let mut declarations = DECLARATIONS.replacen("declare module \"managr\"", &format!("declare module \"{id}\""), 1);
    if preferences {
        // Inside the module's braces: before its last closing one.
        if let Some(end) = declarations.rfind('}') {
            declarations.insert_str(end, PREFERENCES_DECLARATIONS);
        }
    }
    m.declarations(declarations)
}

/// What only the managr-preferences mod may call: the mods and their
/// settings, switches and copies, Managr's permissions, relaunching.
fn preferences_functions(m: HostModule) -> HostModule {
    m
        .function("modList", |_| {
            let mut names = names();
            names.sort_by_key(|n| (!is_fixed(n), n.clone()));
            let list: Vec<serde_json::Value> = names
                .iter()
                .map(|name| {
                    let built_in = builtin_dir().join(name).join("mod.json").is_file();
                    let mut notes = vec![
                        match (is_yours(name), built_in) {
                            (true, true) => "Your copy of a built-in mod",
                            (true, false) => "Yours",
                            _ => "Built in",
                        }
                        .to_string(),
                    ];
                    if is_service(name) {
                        notes.push("Runs without drawing anything".into());
                    } else if is_host(name) {
                        notes.push("A place mods go".into());
                    } else if is_fixed(name) {
                        notes.push("Part of Managr: always on".into());
                    }
                    if let Some(v) = newer_spec(name) {
                        notes.push(format!("Written for mod spec {v}, newer than this Managr"));
                    }
                    if let Some(stack) = stack(name) {
                        notes.push(format!("Made of {}", stack.join(", ")));
                    }
                    notes.extend(placements(name));
                    serde_json::json!({
                        "name": name,
                        "title": title(name).unwrap_or_else(|| name.clone()),
                        "icon": icon(name).filter(|i| crate::assets::has_icon(i)).unwrap_or_else(|| "blocks".into()),
                        "fixed": is_fixed(name),
                        "enabled": is_enabled(name),
                        "builtIn": built_in,
                        "yours": is_yours(name),
                        "notes": notes,
                    })
                })
                .collect();
            Ok(json_to_host(&serde_json::Value::Array(list)))
        })
        .function("setModEnabled", |a| {
            let (name, on) = (a.string(0)?.to_owned(), a.boolean(1)?);
            if !is_fixed(&name) {
                set_enabled(&name, on);
            }
            Ok(HostValue::Null)
        })
        .function("modSettings", |a| Ok(HostValue::Str(settings_document(a.string(0)?))))
        .function("saveModSettings", |a| {
            let name = a.string(0)?;
            // Changed since the editor loaded it (a drag, another window):
            // say so instead of overwriting it.
            if let Ok(loaded) = a.string(2)
                && settings_document(name) != loaded
            {
                return Ok(HostValue::Str(CHANGED_UNDER_YOU.into()));
            }
            Ok(match crate::settings::save_block(name, a.string(1)?) {
                Ok(()) => HostValue::Null,
                Err(e) => HostValue::Str(e),
            })
        })
        .function("checkSettings", |a| {
            Ok(match crate::settings::parse(a.string(0)?) {
                Ok(_) => HostValue::Null,
                Err(e) => HostValue::Str(e),
            })
        })
        .function("settingsChanged", |_| {
            let ms = crate::settings::stamp()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0., |d| d.as_millis() as f64);
            Ok(HostValue::from(ms))
        })
        .function("settingsProblem", |_| Ok(crate::settings::problem().map_or(HostValue::Null, HostValue::Str)))
        .function("copyMod", |a| {
            Ok(match copy_builtin(a.string(0)?) {
                Ok(dir) => {
                    let _ = std::process::Command::new("open").arg(&dir).spawn();
                    HostValue::Null
                }
                Err(e) => HostValue::Str(e),
            })
        })
        .function("dropModCopy", |a| Ok(drop_copy(a.string(0)?).err().map_or(HostValue::Null, HostValue::Str)))
        .function("revealMod", |a| {
            let dir = match a.string(0) {
                Ok(name) if !name.is_empty() => user_dir().join(name),
                _ => user_dir(),
            };
            let _ = std::fs::create_dir_all(user_dir());
            let _ = std::process::Command::new("open").arg(&dir).spawn();
            Ok(HostValue::Null)
        })
        // Off the UI thread: it asks each running helper, which can be slow.
        .async_function("permissions", |_| {
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
            // Managr's own (as it publishes them: this may be a tile's app),
            // then each mod helper's, asked if it's running.
            let now = crate::permissions::published(false);
            let launch = crate::permissions::published(true);
            let own: Vec<serde_json::Value> = now
                .iter()
                .map(|p| {
                    // Allowed since Managr started: the window engine only
                    // picks that up on a fresh start.
                    let needs = p.status == crate::permissions::Status::Allowed
                        && launch.iter().any(|l| l.title == p.title && l.status != p.status);
                    serde_json::json!({
                        "title": p.title, "why": p.why, "status": p.status.key(), "label": p.status.label(),
                        "settingsUrl": p.settings_url, "needsRelaunch": needs,
                    })
                })
                .collect();
            let mut groups = vec![serde_json::json!({ "app": "Managr", "running": true, "permissions": own })];
            for (id, app) in crate::broker::helpers() {
                let asked = crate::broker::ask_running(&id, serde_json::json!({ "op": "permissions" }));
                groups.push(serde_json::json!({ "app": app, "mod": id, "running": asked.is_some(), "permissions": asked.unwrap_or(serde_json::json!([])) }));
            }
                let _ = tx.send_blocking(serde_json::Value::Array(groups));
            });
            Ok(async move {
                let groups = rx.recv().await.map_err(|_| HostError::new("the permissions check was lost"))?;
                Ok(json_to_host(&groups))
            })
        })
        .function("openSystemSettings", |a| {
            let url = a.string(0)?;
            if url.starts_with("x-apple.systempreferences:") {
                crate::permissions::open_settings(url);
            }
            Ok(HostValue::Null)
        })
        .function("relaunchManagr", |_| {
            crate::pin::relaunch_managr();
            Ok(HostValue::Null)
        })
}

/// Gives herdr's base components Managr's colors. Call again when the
/// appearance changes.
pub fn apply_theme(cx: &mut App) {
    let p = palette::p();
    let tokens = serde_json::json!({
        "background": hex(p.rail), "foreground": hex(p.fg),
        "surface": hex(p.column), "surface_foreground": hex(p.fg),
        "primary": hex(p.fg), "primary_foreground": hex(p.rail),
        "secondary": hex(p.wash(0.08)), "secondary_foreground": hex(p.fg),
        "muted": hex(p.wash(0.08)), "muted_foreground": hex(p.muted),
        "accent": hex(p.wash(0.12)), "accent_foreground": hex(p.fg),
        "destructive": "#e5484d", "destructive_foreground": "#ffffff",
        "border": hex(p.border), "input": hex(p.border), "ring": hex(p.muted),
        "selection": hex(p.wash(0.2)),
    });
    match serde_json::from_value::<gpui_base::ColorTokens>(tokens) {
        Ok(colors) => {
            let theme = gpui_base::Theme::global_mut(cx);
            theme.appearance = if p.dark { gpui_base::ThemeAppearance::Dark } else { gpui_base::ThemeAppearance::Light };
            theme.tokens.colors = colors;
        }
        Err(e) => eprintln!("managr: cannot apply the theme to mods: {e}"),
    }
}

thread_local! {
    /// What mods share with each other while Managr runs (`share()`).
    static SHARED: std::cell::RefCell<std::collections::HashMap<String, serde_json::Value>> = std::cell::RefCell::default();
}

/// Whether a mod declared it writes another mod's settings (`"writes"` in
/// its mod.json), as the Rail writes the windows mod's pinned apps.
fn may_write(name: &str, block: &str) -> bool {
    manifest(name).get("writes").and_then(|w| w.as_array()).is_some_and(|w| w.iter().any(|b| b.as_str() == Some(block)))
}

fn host_to_json(v: &HostValue) -> serde_json::Value {
    use serde_json::Value;
    match v {
        HostValue::Null => Value::Null,
        HostValue::Bool(b) => Value::Bool(*b),
        HostValue::Number(n) => serde_json::Number::from_f64(*n).map_or(Value::Null, |n| {
            // Whole numbers stay whole in settings.json (40, not 40.0).
            if n.as_f64().is_some_and(|f| f.fract() == 0.0 && f.abs() < 1e15) { Value::from(n.as_f64().unwrap() as i64) } else { Value::Number(n) }
        }),
        HostValue::Str(s) => Value::String(s.clone()),
        HostValue::Array(a) => Value::Array(a.iter().map(host_to_json).collect()),
        HostValue::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), host_to_json(v))).collect()),
    }
}

fn json_to_host(v: &serde_json::Value) -> HostValue {
    use serde_json::Value;
    match v {
        Value::Null => HostValue::Null,
        Value::Bool(b) => HostValue::Bool(*b),
        Value::Number(n) => HostValue::Number(n.as_f64().unwrap_or(0.)),
        Value::String(s) => HostValue::Str(s.clone()),
        Value::Array(a) => HostValue::Array(a.iter().map(json_to_host).collect()),
        Value::Object(o) => HostValue::Object(o.iter().map(|(k, v)| (k.clone(), json_to_host(v))).collect()),
    }
}

pub fn hex(c: Hsla) -> String {
    let c = Rgba::from(c);
    let b = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b), b(c.a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_versions_compare() {
        assert_eq!(parse_spec("0.1"), Some((0, 1)));
        assert_eq!(parse_spec("1"), Some((1, 0)));
        assert!(parse_spec("0.5").unwrap() > SPEC);
        assert!(parse_spec("0.4").unwrap() <= SPEC);
        assert_eq!(parse_spec("x"), None);
    }

    #[test]
    fn globs_match_names() {
        assert!(glob("com.apple.Music", "com.apple.music"));
        assert!(glob("com.microsoft.*", "com.microsoft.VSCode"));
        assert!(glob("*Code*", "Visual Studio Code.app"));
        // "Code" is inside "Xcode": a match (case doesn't matter).
        assert!(glob("*Code*", "Xcode.app"));
        assert!(!glob("com.apple.*", "dev.herdr.app"));
    }

    #[test]
    fn routes_come_from_settings_and_skip_switched_off_mods() {
        // A one-string `match`, a route without `mod` (the default), and a
        // switched-off mod that the app falls through.
        let file = crate::settings::scratch(
            "routes",
            r#"{ "popover": { "routes": [
                { "match": "com.apple.Music", "mod": "music" },
                { "match": ["com.example.*"] },
                { "match": ["*"], "mod": "window" }
            ] } }"#,
        );
        assert_eq!(for_app("com.apple.Music", Place::Popover).as_deref(), Some("music"));
        assert_eq!(for_app("com.example.app", Place::Popover), None);
        assert_eq!(for_app("com.other.app", Place::Popover).as_deref(), Some("window"));
        crate::settings::set("music", "enabled", serde_json::Value::Bool(false));
        assert_eq!(for_app("com.apple.Music", Place::Popover).as_deref(), Some("window"));
        // Routes that aren't a list: no routes, so no mod.
        std::fs::write(&file, r#"{ "popover": { "routes": "music" } }"#).unwrap();
        assert_eq!(for_app("com.apple.Music", Place::Popover), None);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn old_routes_and_switched_off_mods_move_into_settings() {
        let file = crate::settings::scratch("routes-move", "{}");
        let dir = file.parent().unwrap().to_path_buf();
        std::fs::write(dir.join("routes.json"), r#"[{ "match": ["com.example.app"], "rail": "music", "popover": "none" }]"#).unwrap();
        std::fs::write(dir.join("state.json"), r#"{ "disabled_mods": ["calendar"] }"#).unwrap();
        migrate();
        // Yours first, then the defaults (so Music and the rest keep theirs).
        let rail = crate::settings::get("rail", "routes").unwrap();
        assert_eq!(rail[0], serde_json::json!({ "match": ["com.example.app"], "mod": "music" }));
        assert!(rail.as_array().unwrap().len() > 1);
        let popover = crate::settings::get("popover", "routes").unwrap();
        assert_eq!(popover[0]["mod"], "none");
        assert!(!dir.join("routes.json").exists() && dir.join("routes.json.moved").exists());
        // Switched-off mods: now in their own blocks.
        assert!(!is_enabled("calendar"));
        assert!(crate::state::get_strings("disabled_mods").is_empty());
        // Run again: nothing more happens.
        migrate();
        assert_eq!(crate::settings::get("rail", "routes").unwrap(), rail);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_editor_documents_every_setting() {
        let file = crate::settings::scratch("document", "{}");
        // Trash: no block yet, so every setting commented out, with its unit.
        let trash = settings_document("trash");
        assert!(trash.contains("// \"refresh\": 5,") && trash.contains("In s."), "{trash}");
        // Rail: choices listed, an example in place of a null default, and
        // descriptions wrapped to the editor's width.
        let rail = settings_document("rail");
        assert!(rail.contains("One of \"left\", \"right\", \"bottom\""), "{rail}");
        assert!(rail.contains("// \"length\": 600,"), "{rail}");
        assert!(rail.lines().all(|l| l.chars().count() <= 80), "{rail}");
        // What the editor shows saves as is, and reads back as nothing set.
        assert!(crate::settings::parse(&rail).unwrap().is_empty());
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_comma_already_after_the_last_setting_isnt_doubled() {
        // A block whose last setting already has its comma, comments after
        // it, and settings missing (they're added below): one comma.
        let file = crate::settings::scratch(
            "one-comma",
            "{\n  \"rail\": {\n    // Where it sits.\n    \"position\": \"center\",\n\n    // A note.\n  }\n}\n",
        );
        let rail = settings_document("rail");
        assert!(rail.contains("\"position\": \"center\",\n") && !rail.contains(",,"), "{rail}");
        assert!(crate::settings::parse(&rail).is_ok(), "{rail}");
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn mod_names_are_plain_folder_names() {
        // An empty name would be the whole mods folder; ".." the folder above.
        for bad in ["", ".", "..", "a/b", "../x"] {
            assert!(plain_name(bad).is_err(), "{bad:?}");
        }
        assert!(plain_name("rail").is_ok());
        assert!(drop_copy("").is_err());
    }

    #[test]
    fn glob_edges() {
        // `*` alone matches anything, even nothing.
        assert!(glob("*", "com.apple.Music") && glob("*", ""));
        // No `*`: the whole text, any case.
        assert!(glob("COM.APPLE.MUSIC", "com.apple.music"));
        assert!(!glob("com.apple.Music", "com.apple.MusicHelper"));
        // Start and end can't share characters: "a*a" needs two a's.
        assert!(!glob("a*a", "a"));
        assert!(glob("a*a", "aa"));
        // `**` is the same as `*`; an empty pattern matches only nothing.
        assert!(glob("com.**", "com.x"));
        assert!(glob("", "") && !glob("", "x"));
        // Parts in order.
        assert!(glob("com.*.Browser*", "com.brave.Browser.beta"));
        assert!(!glob("com.*.Browser*", "com.Browser"));
    }

    #[test]
    fn the_first_route_for_a_place_wins() {
        let routes = parse_routes(r#"[
            {"match": ["com.apple.Music"], "rail": "music", "popover": "music"},
            {"match": ["*Code*"], "rail": "code"},
            {"match": ["com.apple.Safari"], "popover": "none"},
            {"match": ["*"], "popover": "window"}
        ]"#);
        let music = ["com.apple.Music", "Music", "Music.app"];
        assert_eq!(pick(&routes, &music, Place::Rail).as_deref(), Some("music"));
        assert_eq!(pick(&routes, &music, Place::Popover).as_deref(), Some("music"));
        // Code: its own rail mod; the popover falls through to `*`.
        let code = ["com.microsoft.VSCode", "Code", "Visual Studio Code.app"];
        assert_eq!(pick(&routes, &code, Place::Rail).as_deref(), Some("code"));
        assert_eq!(pick(&routes, &code, Place::Popover).as_deref(), Some("window"));
        // Safari: "none" wins over the `*` below it.
        assert_eq!(pick(&routes, &["com.apple.Safari", "Safari"], Place::Popover), None);
        // Anything else: its icon in the rail, the window picture in the popover.
        assert_eq!(pick(&routes, &["com.hnc.Discord", "Discord"], Place::Rail), None);
        assert_eq!(pick(&routes, &["com.hnc.Discord", "Discord"], Place::Popover).as_deref(), Some("window"));
    }

    #[test]
    fn stacks_list_their_plugins() {
        let m = serde_json::json!({"title": "Desk", "stack": ["titlebar", "music", "herdr:asks"]});
        assert_eq!(stack_of(&m), Some(vec!["titlebar".to_string(), "music".into(), "herdr:asks".into()]));
        assert_eq!(stack_of(&serde_json::json!({"title": "Music"})), None);
        assert_eq!(stack_of(&serde_json::json!({"stack": []})), None);
    }

    #[test]
    fn hex_is_rgba() {
        assert_eq!(hex(gpui::rgb(0x272524).into()), "#272524ff");
    }
}
