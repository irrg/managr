//! Plugins: views written the way herdr mods are, as a folder with a
//! `main.js` that exports a `View`, run by herdr's own mod runtime
//! (herdr-shell). Sidestep's host module, `sidestep`, plays the part herdr's
//! `herdr` module does: what a plugin can read and do.
//!
//! Which plugin goes where is decided by `widgets/routes.json`, read top to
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
//! popover its windows. `"none"` (or `"icon"` in the rail) means no plugin.
//! A plugin asks `props()` where it is and how big (`place`, `size`: icon,
//! tile or card, `width`, `height`, and the `app` it's drawn for).
//!
//! Plugins live in the repo's `widgets/` folder (next to `app/`), one folder
//! each.

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{AnyView, App, Hsla, Rgba, Window};
use herdr_shell::policy::Policy;
use herdr_shell::{Capabilities, HostError, HostModule, HostObject, HostValue, ShellRuntime};

use crate::palette;

/// What a widget sees of the `sidestep` module, for editors.
const DECLARATIONS: &str = r#"declare module "sidestep" {
  /** Sidestep's colors, as hex strings, for the current appearance. */
  export function theme(): { dark: boolean; rail: string; column: string; fg: string; muted: string; dim: string; border: string };
  /** Runs AppleScript and resolves to its result as text. Each app asks once
   * before Sidestep may control it. */
  export function appleScript(source: string): Promise<string>;
  /** Calendar events overlapping [from, to), in seconds since 1970, all-day
   * ones first. macOS asks once before Sidestep may read calendars. */
  /** The window the popover is about, when it shows the default window
   * widget: its window-server id, title and app. */
  export function popoverWindow(): { id: number; title: string; app: string; opened: number } | null;
  /** Captures a window at most `maxWidth` pixels wide; resolves to a path for
   * `image()` and its size in pixels. Needs Screen Recording permission. */
  export function windowImage(id: number, maxWidth: number): Promise<{ path: string; width: number; height: number }>;
  /** Where this copy of the plugin is and how big: place "rail" or
   * "popover", size "icon" (narrow rail), "tile" (wide rail) or "card"
   * (popover), and its width and height in points. */
  export function props(): { place: string; size: string; width: number; height: number };
  export function events(from: number, to: number): Promise<Array<{ title: string; start: number; end: number; allDay: boolean; calendar: string; color: string; location: string | null }>>;
}
"#;

/// Where widget folders are: `widgets/` beside the app, found from the running
/// executable (`app/target/…`) or the source tree.
pub fn dir(name: &str) -> PathBuf {
    let from_exe = std::env::current_exe().ok().and_then(|exe| {
        exe.ancestors().find(|a| a.join("widgets").is_dir() && a.join("app").is_dir()).map(|a| a.join("widgets"))
    });
    from_exe
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../widgets"))
        .join(name)
}

/// The window a popover is about, for the default window widget.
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

/// Counts popover openings, so a widget can tell a fresh one from a redraw.
static OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);


/// Where a plugin can go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Rail,
    Popover,
}

/// A plugin's title, from its `mod.json`.
pub fn title(plugin: &str) -> Option<String> {
    let text = std::fs::read_to_string(dir(plugin).join("mod.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("title")?.as_str().map(String::from)
}

/// The plugin that pictures an app's biggest window (the usual popover).
pub const WINDOW: &str = "window";

/// One route: which apps, and the plugin for each place it names.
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

/// The plugin for an app in a place, from the first route that matches and
/// names that place. None for no plugin (the icon; the window list).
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

/// The routes, re-read every few seconds (so edits apply without restarting).
fn routes() -> Vec<Route> {
    thread_local! {
        static CACHE: std::cell::RefCell<(Option<std::time::Instant>, Vec<Route>)> = const { std::cell::RefCell::new((None, Vec::new())) };
    }
    CACHE.with_borrow_mut(|(at, list)| {
        if at.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(3)) {
            *list = std::fs::read_to_string(dir("routes.json")).map(|t| parse_routes(&t)).unwrap_or_default();
            *at = Some(std::time::Instant::now());
        }
        list.clone()
    })
}

/// The plugin for an app in a place. `name` is the app's name.
pub fn for_app(bundle: &str, name: &str, place: Place) -> Option<String> {
    let file = crate::pin::app_path(bundle)
        .and_then(|p| std::path::Path::new(&p).file_name().map(|f| f.to_string_lossy().into_owned()));
    let mut names = vec![bundle, name];
    if let Some(f) = &file {
        names.push(f);
    }
    pick(&routes(), &names, place)
}

/// The runtime, made once; widgets share it.
pub struct Widgets {
    runtime: Option<Rc<ShellRuntime>>,
    /// One per loaded widget: reloads it when its files change.
    watchers: Vec<herdr_shell::Watcher>,
    roots: std::collections::HashMap<String, gpui::Entity<herdr_shell::ShellRoot>>,
    props: std::collections::HashMap<String, std::rc::Rc<std::cell::RefCell<serde_json::Value>>>,
}

impl Widgets {
    pub fn new(cx: &mut App) -> Self {
        herdr_shell::init(cx);
        apply_theme(cx);
        let runtime = ShellRuntime::new(cx).map_err(|e| eprintln!("sidestep: widgets are off: {e:#}")).ok();
        Widgets { runtime, watchers: Vec::new(), roots: Default::default(), props: Default::default() }
    }

    /// Loads a widget folder as a view to put in the window.
    /// Loads a plugin as a view, kept as `key` (one plugin can be loaded
    /// once per place), told where it is through `props`.
    pub fn load(&mut self, name: &str, key: &str, props: serde_json::Value, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let cell = std::rc::Rc::new(std::cell::RefCell::new(props));
        self.props.insert(key.to_string(), cell.clone());
        let policy = policy(name, key, cell).map_err(|e| e.to_string())?;
        self.load_from(key, dir(name), policy, window, cx)
    }

    /// Makes a loaded plugin fill its host instead of fitting its content.
    pub fn fill(&self, key: &str, cx: &mut App) {
        if let Some(root) = self.roots.get(key) {
            root.update(cx, |r, cx| r.set_fit_content(false, cx));
        }
    }

    /// Tells a loaded plugin it's somewhere else or another size, and redraws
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
        let dir = crate::herdr_compat::mod_dir(name).ok_or_else(|| format!("herdr mod {name} isn't installed"))?;
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let store = home.join(".config/sidestep/widgets").join(format!("herdr-{name}.json"));
        let policy = Policy::new()
            .with_application(format!("sidestep.herdr.{name}"))
            .with_capabilities(Capabilities::new().read_roots([dir.clone(), crate::herdr_compat::home()]).storage(true))
            .with_shared_storage_path(store)
            .with_host_module(crate::herdr_compat::module())
            .map_err(|e| e.to_string())?;
        self.load_from(&format!("herdr:{name}"), dir, policy, window, cx)
    }

    fn load_from(&mut self, name: &str, dir: PathBuf, policy: Policy, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let runtime = self.runtime.as_ref().ok_or("widgets are off")?;
        herdr_shell::policy::set_default(policy);
        let root = runtime.try_load(dir, window, cx).map_err(|e| format!("{e:#}"))?;
        // As tall as the widget draws, not the size of its parent: a popover
        // grows to fit what's in it.
        root.update(cx, |r, cx| r.set_fit_content(true, cx));
        // Edits show up without restarting, as with herdr's mods.
        match runtime.watch(&root, window, cx) {
            Ok(watcher) => self.watchers.push(watcher),
            Err(e) => eprintln!("sidestep: widget {name} won't reload on edits: {e:#}"),
        }
        self.roots.insert(name.to_string(), root.clone());
        Ok(root.into())
    }

    /// Draws a widget again, for when what it reads from Sidestep changed.
    pub fn refresh(&self, name: &str, cx: &mut App) {
        OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let (Some(runtime), Some(root)) = (&self.runtime, self.roots.get(name)) {
            let _ = runtime.refresh(root, cx);
        }
    }
}

/// What a widget may do: read its own folder, keep its own storage, and use
/// the `sidestep` module. No network, no running programs.
fn policy(name: &str, key: &str, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> Result<Policy, HostError> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let store = home.join(".config/sidestep/widgets").join(format!("{}.json", key.replace(':', "-")));
    if let Some(parent) = store.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    Policy::new()
        .with_application(format!("sidestep.{}", key.replace(':', ".")))
        .with_capabilities(Capabilities::new().read_roots([dir(name)]).storage(true))
        .with_shared_storage_path(store)
        .with_host_module(module(props))
}

fn module(props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> HostModule {
    HostModule::new("sidestep")
        .function("props", move |_| Ok(json_to_host(&props.borrow())))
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
        Err(e) => eprintln!("sidestep: widget theme: {e}"),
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
        // Code: its own rail plugin; the popover falls through to `*`.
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
    fn hex_is_rgba() {
        assert_eq!(hex(gpui::rgb(0x272524).into()), "#272524ff");
    }
}
