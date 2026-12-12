//! Mods: views written the way herdr mods are, as a folder with a
//! `main.js` that exports a `View`, run by herdr's own mod runtime
//! (herdr-shell). Sidestep's host module, `sidestep`, plays the part herdr's
//! `herdr` module does: what a mod can read and do.
//!
//! Which mod goes where is decided by `mods/routes.json` (built in) and `~/.config/sidestep/routes.json` (yours, checked first), read top to
//! bottom like a router's routes: for each place (the rail, the popover), the
//! first route that matches the app and names that place wins. `*` at the
//! bottom catches every other app:
//!
//! ```json
//! [
//!   { "match": ["com.apple.Music"], "rail": "music", "popover": "music" },
//!   { "match": ["*"], "popover": "window" }
//! ]
//! ```
//!
//! `match`: bundle ids or app names, `*` for any run of characters
//! (`"com.microsoft.*"`, `"*Code*"`), checked against the bundle id, the app's
//! name and its `.app` file name. A place left out falls through to the
//! routes below; with no route for it, the rail shows the app's icon and the
//! popover its windows. `"none"` (or `"icon"` in the rail) means no mod.
//! A mod asks `props()` where it is and how big (`place`, `size`: icon,
//! tile or card, `width`, `height`, and the `app` it's drawn for).
//!
//! Mods live in `~/Library/Application Support/Sidestep/mods/` (yours) and
//! built into the app (the repo's `mods/` folder); one folder each, yours
//! overriding a built-in of the same name. Their storage is in
//! `~/Library/Application Support/Sidestep/storage/`.

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{AnyView, App, Hsla, Rgba, Window};
use herdr_shell::policy::Policy;
use herdr_shell::{Capabilities, HostError, HostModule, HostObject, HostValue, ShellRuntime};

use crate::palette;

/// What a mod sees of the `sidestep` module, for editors.
const DECLARATIONS: &str = r#"declare module "sidestep" {
  /** Sidestep's colors, as hex strings, for the current appearance. */
  export function theme(): { dark: boolean; rail: string; column: string; fg: string; muted: string; dim: string; border: string };
  /** Runs AppleScript and resolves to its result as text. Each app asks once
   * before Sidestep may control it. */
  export function appleScript(source: string): Promise<string>;
  /** Calendar events overlapping [from, to), in seconds since 1970, all-day
   * ones first. macOS asks once before Sidestep may read calendars. */
  /** The window the popover is about, when it shows the default window
   * name: its window-server id, title and app. */
  export function popoverWindow(): { id: number; title: string; app: string; opened: number } | null;
  /** Captures a window at most `maxWidth` pixels wide; resolves to a path for
   * `image()` and its size in pixels. Needs Screen Recording permission. */
  export function windowImage(id: number, maxWidth: number): Promise<{ path: string; width: number; height: number }>;
  /** Where this copy of the name is and how big: place "rail" or
   * "popover", size "icon" (narrow rail), "tile" (wide rail) or "card"
   * (popover), and its width and height in points. */
  /** This mod's settings: the defaults from its mod.json `settings`, then
   * what the user set in ~/.config/sidestep/settings.json. */
  export function settings(): Record<string, any>;
  export function props(): { place: string; size: string; width: number; height: number };
  /** Closes the window this name is in (for chrome mods). */
  export function closeWindow(): null;
  /** Starts moving the window with the pointer; call on mouse down. */
  export function moveWindow(): null;
  export function events(from: number, to: number): Promise<Array<{ title: string; start: number; end: number; allDay: boolean; calendar: string; color: string; location: string | null }>>;
}
"#;

/// Sidestep's folder in Application Support (mods you install, mod storage).
pub fn support() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/Sidestep")
}

/// Your mods: `~/Library/Application Support/Sidestep/mods/`.
pub fn user_dir() -> PathBuf {
    support().join("mods")
}

/// The built-in mods: the repo's `mods/` for a build run from the repo
/// (so edits reload live), else the copy inside the app.
pub fn builtin_dir() -> PathBuf {
    let exe = std::env::current_exe().ok();
    let repo = exe.as_ref().and_then(|exe| exe.ancestors().find(|a| a.join("mods").is_dir() && a.join("app").is_dir()).map(|a| a.join("mods")));
    let bundled = exe.as_ref().and_then(|exe| {
        exe.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).map(|a| a.join("Contents/Resources/mods"))
    });
    repo.or(bundled.filter(|d| d.is_dir()))
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../mods"))
}

/// A mod's folder: yours, if you have one by that name (it overrides the
/// built-in), else the built-in one.
pub fn dir(name: &str) -> PathBuf {
    let mine = user_dir().join(name);
    if !name.is_empty() && mine.join("mod.json").is_file() {
        return mine;
    }
    builtin_dir().join(name)
}

const DISABLED: &str = "disabled_mods";

/// Whether a mod is on (Preferences › Mods).
pub fn is_enabled(name: &str) -> bool {
    !crate::state::get_strings(DISABLED).iter().any(|d| d == name)
}

/// Turns a mod on or off; routes are re-read at once.
pub fn set_enabled(name: &str, on: bool) {
    let mut list: Vec<String> = crate::state::get_strings(DISABLED).into_iter().filter(|d| d != name).collect();
    if !on {
        list.push(name.to_string());
    }
    crate::state::set_strings(DISABLED, &list);
    ROUTES.with_borrow_mut(|(at, _)| *at = None);
}

/// Copies the built-in mods you don't have yet into your mods folder, so
/// they can be worked on there (yours win over the built-ins by name).
pub fn seed() {
    let (from, to) = (builtin_dir(), user_dir());
    let Ok(entries) = std::fs::read_dir(&from) else { return };
    for e in entries.flatten() {
        let src = e.path();
        let dst = to.join(e.file_name());
        if src.join("mod.json").is_file() && !dst.exists() {
            if let Err(err) = copy_dir(&src, &dst) {
                eprintln!("sidestep: cannot copy mod {}: {err}", src.display());
            }
        }
    }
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

/// Your routes file: ~/.config/sidestep/routes.json (checked first).
fn user_routes_path() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep/routes.json")
}

/// Your routes as written, for editing. The first edit starts from the
/// built-in routes, so what Places shows is exactly what's edited.
fn user_routes() -> Vec<serde_json::Value> {
    let text = std::fs::read_to_string(user_routes_path()).or_else(|_| std::fs::read_to_string(builtin_dir().join("routes.json")));
    text.ok().and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok()).unwrap_or_default()
}

fn save_user_routes(list: &[serde_json::Value]) {
    let text = serde_json::to_string_pretty(list).unwrap_or_else(|_| "[]".into());
    let _ = std::fs::write(user_routes_path(), text + "\n");
    ROUTES.with_borrow_mut(|(at, _)| *at = None);
}

fn place_key(place: Place) -> &'static str {
    match place {
        Place::Rail => "rail",
        Place::Popover => "popover",
    }
}

/// One route as Places edits it.
#[derive(Clone, Debug)]
pub struct EditRoute {
    /// Its position in your routes file.
    pub index: usize,
    /// Which apps, in words.
    pub apps: String,
    /// The mod it gets, or None for the place's default.
    pub chosen: Option<String>,
    /// The `*` route: changed, never removed, always last.
    pub catch_all: bool,
}

/// A place's routes, for editing (from your routes file, or the built-in
/// ones before the first edit).
pub fn editable(place: Place) -> Vec<EditRoute> {
    let key = place_key(place);
    user_routes()
        .iter()
        .enumerate()
        .filter_map(|(index, r)| {
            let m = r.get(key)?.as_str()?;
            let matches: Vec<String> = match &r["match"] {
                serde_json::Value::String(one) => vec![one.clone()],
                v => v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(),
            };
            Some(EditRoute {
                index,
                apps: matches.iter().map(|x| app_words(x)).collect::<Vec<_>>().join(", "),
                chosen: (!matches!(m, "none" | "icon")).then(|| m.to_string()),
                catch_all: matches.iter().any(|x| x == "*"),
            })
        })
        .collect()
}

/// Gives a route a mod in a place (None: the place's default).
pub fn set_route(place: Place, index: usize, chosen: Option<String>) {
    let mut list = user_routes();
    if let Some(r) = list.get_mut(index).and_then(|r| r.as_object_mut()) {
        let default = if place == Place::Rail { "icon" } else { "none" };
        r.insert(place_key(place).into(), serde_json::Value::from(chosen.unwrap_or_else(|| default.into())));
    }
    save_user_routes(&list);
}

/// Takes a place off a route; a route with no places left goes.
pub fn remove_route(place: Place, index: usize) {
    let mut list = user_routes();
    if let Some(r) = list.get_mut(index).and_then(|r| r.as_object_mut()) {
        r.remove(place_key(place));
    }
    let list: Vec<serde_json::Value> = list.into_iter().filter(|r| r.get("rail").is_some() || r.get("popover").is_some()).collect();
    save_user_routes(&list);
}

/// Adds an app to a place, before the catch-all (so it wins), with the
/// place's default until a mod is chosen.
pub fn add_route(place: Place, bundle: &str) {
    let mut list = user_routes();
    let default = if place == Place::Rail { "icon" } else { "none" };
    let route = serde_json::json!({ "match": [bundle], place_key(place): default });
    let at = list.iter().position(|r| r["match"].as_array().is_some_and(|m| m.iter().any(|x| x == "*"))).unwrap_or(list.len());
    list.insert(at, route);
    save_user_routes(&list);
}

/// A place's routes, in order, in words: which apps (in words) get which
/// mod (its name, or None for the place's default: the app's icon in the
/// rail, its window or tab list in a popover).
pub fn place_routes(place: Place) -> Vec<(String, Option<String>)> {
    // Unfiltered: Preferences shows every route, a disabled mod's included.
    let disabled = crate::state::get_strings(DISABLED);
    let mut out = Vec::new();
    for r in routes_all() {
        let m = match place {
            Place::Rail => r.rail.clone(),
            Place::Popover => r.popover.clone(),
        };
        let Some(m) = m else { continue };
        let apps: Vec<String> = r.matches.iter().map(|x| app_words(x)).collect();
        let shown = (!matches!(m.as_str(), "none" | "icon")).then_some(m);
        let _ = &disabled;
        out.push((apps.join(", "), shown));
    }
    out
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
    let mut out: Vec<String> = [user_dir(), builtin_dir()]
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter(|e| e.path().join("mod.json").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The window a popover is about, for the default window mod.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: u32,
    pub title: String,
    pub app: String,
}

thread_local! {
    static TARGET: std::cell::RefCell<Option<Target>> = const { std::cell::RefCell::new(None) };
}

/// Sets the window the popover is about. True when it changed.
pub fn set_target(target: Option<Target>) -> bool {
    TARGET.with_borrow_mut(|t| {
        let changed = *t != target;
        *t = target;
        changed
    })
}

/// Counts popover openings, so a mod can tell a fresh one from a redraw.
static OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);


/// Where a mod can go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Place {
    Rail,
    Popover,
}

/// A mod's `mod.json`, or null.
fn manifest(name: &str) -> serde_json::Value {
    std::fs::read_to_string(dir(name).join("mod.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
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

/// A mod's settings as its `mod.json` declares them: each key, what it's
/// for, and its default (as JSON text), for Preferences to list.
pub fn settings_schema(name: &str) -> Vec<(String, String, String)> {
    let m = manifest(name);
    let Some(fields) = m.get("settings").and_then(|x| x.as_object()) else { return Vec::new() };
    fields
        .iter()
        .map(|(key, f)| {
            let mut title = f.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if let Some(opts) = f.get("options").and_then(|x| x.as_array()) {
                let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
                title = format!("{title} ({})", opts.join(", "));
            }
            let default = f.get("default").map(|d| d.to_string()).unwrap_or_else(|| "null".into());
            (key.clone(), title, default)
        })
        .collect()
}

/// A service: a built-in mod that draws nothing (the window manager), only
/// keeps its settings.
pub fn is_service(name: &str) -> bool {
    manifest(name).get("service").and_then(|x| x.as_bool()).unwrap_or(false)
}

/// A host: a mod that's a place others go (the rail, popovers), drawn by
/// Sidestep. It has a surface but no script, and can't be routed to.
pub fn is_host(name: &str) -> bool {
    manifest(name).get("host").and_then(|x| x.as_bool()).unwrap_or(false)
}

/// The mod spec this Sidestep implements (mods/README.md). 0.x may break
/// between versions; from 1.0, every 1.x only adds.
pub const SPEC: (u32, u32) = (0, 2);

/// A spec version, "0.1" → (0, 1).
fn parse_spec(v: &str) -> Option<(u32, u32)> {
    let (major, minor) = v.trim().split_once('.').unwrap_or((v.trim(), "0"));
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The spec a mod was written for, when it's newer than this Sidestep's:
/// it may use something not here yet.
pub fn newer_spec(name: &str) -> Option<String> {
    let v = manifest(name).get("spec")?.as_str()?.to_string();
    (parse_spec(&v)? > SPEC).then_some(v)
}

/// A tile's mod, from its window title ("Sidestep · Desk" → "desk"): the
/// mod whose `mod.json` title matches, else none.
pub fn by_tile_title(window_title: &str) -> Option<String> {
    let title = window_title.strip_prefix("Sidestep · ")?;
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
            (m.get("launch").and_then(|x| x.as_bool()) == Some(true) && is_enabled(&name))
                .then(|| (name.clone(), m.get("title").and_then(|x| x.as_str()).unwrap_or(&name).to_string()))
        })
        .collect();
    out.sort();
    out
}

/// The mod that pictures an app's biggest window (the usual popover).
pub const WINDOW: &str = "window";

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
        eprintln!("sidestep: routes.json isn't a list");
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

// The routes, re-read every few seconds (so edits apply without restarting).
/// Every route, yours then built in, as written (disabled mods included).
fn routes_all() -> Vec<Route> {
    let mine = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep/routes.json");
    [mine, builtin_dir().join("routes.json")]
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .flat_map(|t| parse_routes(&t))
        .collect()
}

thread_local! {
    static ROUTES: std::cell::RefCell<(Option<std::time::Instant>, Vec<Route>)> = const { std::cell::RefCell::new((None, Vec::new())) };
}

/// The routes, with disabled mods' places left out (so those apps fall
/// through to the routes below).
fn routes() -> Vec<Route> {
    ROUTES.with_borrow_mut(|(at, list)| {
        if at.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(3)) {
            // Yours first (~/.config/sidestep/routes.json), then the built-ins.
            let mine = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep/routes.json");
            *list = [mine, builtin_dir().join("routes.json")]
                .iter()
                .filter_map(|path| std::fs::read_to_string(path).ok())
                .flat_map(|t| parse_routes(&t))
                .collect();
            let disabled = crate::state::get_strings(DISABLED);
            let off = |m: &mut Option<String>| {
                if m.as_ref().is_some_and(|m| disabled.contains(m)) {
                    *m = None;
                }
            };
            for r in list.iter_mut() {
                off(&mut r.rail);
                off(&mut r.popover);
            }
            *at = Some(std::time::Instant::now());
        }
        list.clone()
    })
}

/// The mod for an app in a place. `name` is the app's name.
pub fn for_app(bundle: &str, name: &str, place: Place) -> Option<String> {
    let file = crate::pin::app_path(bundle)
        .and_then(|p| std::path::Path::new(&p).file_name().map(|f| f.to_string_lossy().into_owned()));
    let mut names = vec![bundle, name];
    if let Some(f) = &file {
        names.push(f);
    }
    pick(&routes(), &names, place)
}

/// The runtime, made once; mods share it.
pub struct Mods {
    runtime: Option<Rc<ShellRuntime>>,
    /// One per loaded mod: reloads it when its files change.
    watchers: Vec<herdr_shell::Watcher>,
    roots: std::collections::HashMap<String, gpui::Entity<herdr_shell::ShellRoot>>,
    props: std::collections::HashMap<String, std::rc::Rc<std::cell::RefCell<serde_json::Value>>>,
}

impl Mods {
    pub fn new(cx: &mut App) -> Self {
        herdr_shell::init(cx);
        apply_theme(cx);
        let runtime = ShellRuntime::new(cx).map_err(|e| eprintln!("sidestep: mods are off: {e:#}")).ok();
        Mods { runtime, watchers: Vec::new(), roots: Default::default(), props: Default::default() }
    }

    /// Loads a mod folder as a view to put in the window.
    /// Loads a mod as a view, kept as `key` (one mod can be loaded
    /// once per place), told where it is through `props`.
    pub fn load(&mut self, name: &str, key: &str, props: serde_json::Value, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let cell = std::rc::Rc::new(std::cell::RefCell::new(props));
        self.props.insert(key.to_string(), cell.clone());
        if let Some(v) = newer_spec(name) {
            eprintln!("sidestep: mod {name} is written for spec {v}, newer than this Sidestep's {}.{}", SPEC.0, SPEC.1);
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
    /// with Sidestep standing in for herdr's module. Kept as `herdr:<name>`.
    pub fn load_herdr_mod(&mut self, name: &str, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let dir = crate::herdr_compat::mod_dir(name).ok_or_else(|| format!("herdr name {name} isn't installed"))?;
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let _ = &home;
        let store = support().join("storage").join(format!("herdr-{name}.json"));
        let _ = std::fs::create_dir_all(store.parent().unwrap_or(&support()));
        let policy = Policy::new()
            .with_application(format!("sidestep.herdr.{name}"))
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
            Ok(watcher) => self.watchers.push(watcher),
            Err(e) => eprintln!("sidestep: name {name} won't reload on edits: {e:#}"),
        }
        self.roots.insert(name.to_string(), root.clone());
        Ok(root.into())
    }

    /// Draws a mod again, for when what it reads from Sidestep changed.
    pub fn refresh(&self, name: &str, cx: &mut App) {
        OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let (Some(runtime), Some(root)) = (&self.runtime, self.roots.get(name)) {
            let _ = runtime.refresh(root, cx);
        }
    }
}

/// What a mod may do: read its own folder, keep its own storage, and use
/// the `sidestep` module. No network, no running programs.
fn policy(name: &str, key: &str, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> Result<Policy, HostError> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let _ = &home;
    let store = support().join("storage").join(format!("{}.json", key.replace(':', "-")));
    if let Some(parent) = store.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    Policy::new()
        .with_application(format!("sidestep.{}", key.replace(':', ".")))
        .with_capabilities(Capabilities::new().read_roots([dir(name)]).storage(true))
        .with_shared_storage_path(store)
        .with_host_module(module(name.to_string(), props))
}

fn module(name: String, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> HostModule {
    HostModule::new("sidestep")
        .function("props", move |_| Ok(json_to_host(&props.borrow())))
        // This mod's settings: its schema's defaults, then what you set in
        // settings.json.
        .function("settings", move |_| {
            let schema = manifest(&name).get("settings").cloned().unwrap_or_default();
            Ok(json_to_host(&serde_json::Value::Object(crate::settings::values(&name, &schema))))
        })
        // Window controls, for chrome mods. Closing waits for the current
        // event to finish: the window can't go away under its own handler.
        .function("closeWindow", |_| {
            herdr_shell::with_current(|window, cx| window.defer(cx, |window, _| window.remove_window()));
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
                .into())
        })
        .async_function("appleScript", |a| {
            let source = a.string(0)?.to_owned();
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::tabs::script_text(&source));
            });
            Ok(async move {
                let text = rx.recv().await.map_err(|_| HostError::new("the script was lost"))?.map_err(HostError::new)?;
                Ok(HostValue::from(text))
            })
        })
        .function("popoverWindow", |_| {
            Ok(TARGET.with_borrow(|t| match t {
                Some(t) => HostObject::new()
                    .field("id", t.id as f64)
                    .field("title", t.title.clone())
                    .field("app", t.app.clone())
                    .field("opened", OPENED.load(std::sync::atomic::Ordering::Relaxed) as f64)
                    .into(),
                None => HostValue::Null,
            }))
        })
        .async_function("windowImage", |a| {
            let (id, max_width) = (a.number(0)? as u32, a.number(1)?);
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::capture::window(id, max_width));
            });
            Ok(async move {
                let shot = rx.recv().await.map_err(|_| HostError::new("the capture was lost"))?.map_err(HostError::new)?;
                Ok(HostObject::new()
                    .field("path", shot.path)
                    .field("width", shot.width as f64)
                    .field("height", shot.height as f64)
                    .into())
            })
        })
        .async_function("events", |a| {
            let (from, to) = (a.number(0)?, a.number(1)?);
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::calendar::events(from, to));
            });
            Ok(async move {
                let list = rx.recv().await.map_err(|_| HostError::new("the calendar read was lost"))?.map_err(HostError::new)?;
                Ok(json_to_host(&serde_json::to_value(list).unwrap_or_default()))
            })
        })
        .declarations(DECLARATIONS)
}

/// Gives herdr's base components Sidestep's colors. Call again when the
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
        Err(e) => eprintln!("sidestep: name theme: {e}"),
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
        assert!(parse_spec("0.3").unwrap() > SPEC);
        assert!(parse_spec("0.2").unwrap() <= SPEC);
        assert_eq!(parse_spec("x"), None);
    }

    #[test]
    fn globs_match_names() {
        assert!(glob("com.apple.Music", "com.apple.music"));
        assert!(glob("com.microsoft.*", "com.microsoft.VSCode"));
        assert!(glob("*Code*", "Visual Studio Code.app"));
        assert!(!glob("*Code*", "Xcode.app") == false);
        assert!(!glob("com.apple.*", "dev.herdr.app"));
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
        let m = serde_json::json!({"title": "Desk", "stack": ["chrome", "music", "herdr:asks"]});
        assert_eq!(stack_of(&m), Some(vec!["chrome".to_string(), "music".into(), "herdr:asks".into()]));
        assert_eq!(stack_of(&serde_json::json!({"title": "Music"})), None);
        assert_eq!(stack_of(&serde_json::json!({"stack": []})), None);
    }

    #[test]
    fn hex_is_rgba() {
        assert_eq!(hex(gpui::rgb(0x272524).into()), "#272524ff");
    }
}
