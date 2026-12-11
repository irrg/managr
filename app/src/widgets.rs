//! Widgets: small views written the way herdr mods are, as a folder with a
//! `main.js` that exports a `View`, run by herdr's own mod runtime
//! (herdr-shell). Sidestep's host module, `sidestep`, plays the part herdr's
//! `herdr` module does: what a widget can read and do.
//!
//! Widgets live in the repo's `widgets/` folder (next to `app/`), one folder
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

/// The widget shown for an app with one window and no widget of its own.
pub const DEFAULT: &str = "window";

/// The widget for an app, by bundle id: the folder whose `mod.json` names it
/// as `"app"`.
pub fn for_app(bundle: &str) -> Option<String> {
    let root = dir("");
    std::fs::read_dir(&root).ok()?.flatten().find_map(|entry| {
        let text = std::fs::read_to_string(entry.path().join("mod.json")).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
        // The default window widget has no app.
        (manifest.get("app")?.as_str()? == bundle).then(|| entry.file_name().to_string_lossy().into_owned())
    })
}

/// The runtime, made once; widgets share it.
pub struct Widgets {
    runtime: Option<Rc<ShellRuntime>>,
    /// One per loaded widget: reloads it when its files change.
    watchers: Vec<herdr_shell::Watcher>,
    roots: std::collections::HashMap<String, gpui::Entity<herdr_shell::ShellRoot>>,
}

impl Widgets {
    pub fn new(cx: &mut App) -> Self {
        herdr_shell::init(cx);
        apply_theme(cx);
        let runtime = ShellRuntime::new(cx).map_err(|e| eprintln!("sidestep: widgets are off: {e:#}")).ok();
        Widgets { runtime, watchers: Vec::new(), roots: Default::default() }
    }

    /// Loads a widget folder as a view to put in the window.
    pub fn load(&mut self, name: &str, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let policy = policy(name).map_err(|e| e.to_string())?;
        self.load_from(name, dir(name), policy, window, cx)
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
fn policy(name: &str) -> Result<Policy, HostError> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let store = home.join(".config/sidestep/widgets").join(format!("{name}.json"));
    if let Some(parent) = store.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    Policy::new()
        .with_application(format!("sidestep.{name}"))
        .with_capabilities(Capabilities::new().read_roots([dir(name)]).storage(true))
        .with_shared_storage_path(store)
        .with_host_module(module())
}

fn module() -> HostModule {
    HostModule::new("sidestep")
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
    fn hex_is_rgba() {
        assert_eq!(hex(gpui::rgb(0x272524).into()), "#272524ff");
    }
}
