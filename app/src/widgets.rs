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

/// The widget for an app, by bundle id: the folder whose `mod.json` names it
/// as `"app"`.
pub fn for_app(bundle: &str) -> Option<String> {
    let root = dir("");
    std::fs::read_dir(&root).ok()?.flatten().find_map(|entry| {
        let text = std::fs::read_to_string(entry.path().join("mod.json")).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
        (manifest.get("app")?.as_str()? == bundle).then(|| entry.file_name().to_string_lossy().into_owned())
    })
}

/// The runtime, made once; widgets share it.
pub struct Widgets {
    runtime: Option<Rc<ShellRuntime>>,
    /// One per loaded widget: reloads it when its files change.
    watchers: Vec<herdr_shell::Watcher>,
}

impl Widgets {
    pub fn new(cx: &mut App) -> Self {
        herdr_shell::init(cx);
        apply_theme(cx);
        let runtime = ShellRuntime::new(cx).map_err(|e| eprintln!("sidestep: widgets are off: {e:#}")).ok();
        Widgets { runtime, watchers: Vec::new() }
    }

    /// Loads a widget folder as a view to put in the window.
    pub fn load(&mut self, name: &str, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let runtime = self.runtime.as_ref().ok_or("widgets are off")?;
        let policy = policy(name).map_err(|e| e.to_string())?;
        herdr_shell::policy::set_default(policy);
        let root = runtime.try_load(dir(name), window, cx).map_err(|e| format!("{e:#}"))?;
        // As tall as the widget draws, not the size of its parent: a popover
        // grows to fit what's in it.
        root.update(cx, |r, cx| r.set_fit_content(true, cx));
        // Edits show up without restarting, as with herdr's mods.
        match runtime.watch(&root, window, cx) {
            Ok(watcher) => self.watchers.push(watcher),
            Err(e) => eprintln!("sidestep: widget {name} won't reload on edits: {e:#}"),
        }
        Ok(root.into())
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

fn hex(c: Hsla) -> String {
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
