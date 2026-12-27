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
//! Mods live in `~/.config/managr/mods/` (yours) and built into the app
//! (the repo's `mods/` folder); one folder each, yours overriding a built-in
//! of the same name. Their storage is in `~/.config/managr/storage/`
//! (crate::paths, decision 0034).

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{AnyView, App, Hsla, Rgba, Window};
use herdr_shell::policy::Policy;
use herdr_shell::{Capabilities, HostError, HostModule, HostObject, HostValue, ShellRuntime};

use crate::palette;

mod convert;
mod declarations;
mod document;
mod folder;
mod host;
mod literals;
mod manifest;
mod routes;
mod theme;
mod watch;

use convert::*;
use declarations::*;
pub use document::*;
pub use folder::*;
pub use host::*;
pub use literals::*;
pub use manifest::*;
pub use routes::*;
pub use theme::*;

static CHECKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// True in `Managr check`: the mod is loaded to see that it loads and draws,
/// so it's told (`checking()`), and host verbs that act on the world do
/// nothing (mods::host). Set once, before any mod loads; never unset.
pub fn checking() -> bool {
    CHECKING.load(std::sync::atomic::Ordering::SeqCst)
}

/// Starts a check. `yours`: the checked mod is in your mods folder, so the
/// mods it embeds are found as Managr finds them (yours over built-ins);
/// otherwise only built-ins, whatever your folder holds (dir()).
pub fn start_checking(yours: bool) {
    CHECK_READS_YOURS.store(yours, std::sync::atomic::Ordering::SeqCst);
    CHECKING.store(true, std::sync::atomic::Ordering::SeqCst);
}

static CHECK_READS_YOURS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// In a check, whether your mods folder is looked in (start_checking).
pub(crate) fn check_reads_yours() -> bool {
    CHECK_READS_YOURS.load(std::sync::atomic::Ordering::SeqCst)
}

thread_local! {
    /// The one runtime, shared by the rail, popovers, surfaces and the
    /// mods embedded in them: the first Mods makes it (or a check gives
    /// its own, share_runtime). Kept for the life of the process, never
    /// dropped: dropping it as the thread ends (a check exits from inside
    /// GPUI's loop) would reach thread-locals already gone.
    static RUNTIME: std::cell::RefCell<std::mem::ManuallyDrop<Option<Rc<ShellRuntime>>>> = const { std::cell::RefCell::new(std::mem::ManuallyDrop::new(None)) };
}

thread_local! {
    /// Whether each loaded mod's views run trusted (built in, and drawn
    /// by Managr or inside built-ins only), by the entity id of its root
    /// and of the script view in it: what `Mod()` asks of the mod it's
    /// drawn in (embed.rs), so an embedded mod is never trusted beyond its
    /// host (MAN-37). Not listed: not trusted.
    static VIEW_TRUST: std::cell::RefCell<std::collections::HashMap<gpui::EntityId, bool>> = std::cell::RefCell::default();
    /// The mod each loaded view belongs to, and the key it's kept under,
    /// by the same ids: what `Mod()` asks to know which host embeds what
    /// (embed.rs, hosted()).
    static VIEW_MOD: std::cell::RefCell<std::collections::HashMap<gpui::EntityId, (String, String)>> = std::cell::RefCell::default();
}

/// Whether the mod a view belongs to runs trusted; None for a view no
/// mod was loaded as (the caller treats that as not trusted).
pub fn view_trusted(id: gpui::EntityId) -> Option<bool> {
    VIEW_TRUST.with_borrow(|t| t.get(&id).copied())
}

/// The mod a view belongs to and the key it's kept under; None for a
/// view no mod was loaded as.
pub fn view_mod(id: gpui::EntityId) -> Option<(String, String)> {
    VIEW_MOD.with_borrow(|t| t.get(&id).cloned())
}

/// The ids a loaded root answers for in VIEW_TRUST.
fn view_ids(root: &gpui::Entity<herdr_shell::ShellRoot>, cx: &App) -> [gpui::EntityId; 2] {
    [root.entity_id(), root.read(cx).content().entity_id()]
}

/// Whether a mod loaded inside a host runs trusted: built in, and its
/// host trusted (MAN-37). Mods Managr loads itself have a trusted host.
pub fn trusted_under(name: &str, host_trusted: bool) -> bool {
    host_trusted && is_trusted(name)
}

fn runtime() -> Option<Rc<ShellRuntime>> {
    RUNTIME.with_borrow(|r| (**r).clone())
}

fn set_runtime(runtime: Option<Rc<ShellRuntime>>) {
    RUNTIME.with_borrow_mut(|r| **r = runtime);
}

/// Makes `runtime` the one embedded mods load on (a check's).
pub fn share_runtime(runtime: Rc<ShellRuntime>) {
    set_runtime(Some(runtime));
}

/// How a loaded mod is watched for edits: herdr-shell's watcher (built-ins,
/// herdr's mods), or Managr's (yours: watch.rs, which writes `.error`).
/// Dropping either stops it.
#[allow(dead_code)]
enum Watching {
    Herdr(herdr_shell::Watcher),
    Own(gpui::Task<()>),
}

/// The runtime, made once; mods share it.
pub struct Mods {
    runtime: Option<Rc<ShellRuntime>>,
    /// One per loaded mod: reloads it when its files change.
    watchers: std::collections::HashMap<String, Watching>,
    roots: std::collections::HashMap<String, gpui::Entity<herdr_shell::ShellRoot>>,
    props: std::collections::HashMap<String, std::rc::Rc<std::cell::RefCell<serde_json::Value>>>,
    /// The ids each kept root answers for in VIEW_TRUST, by key.
    view_ids: std::collections::HashMap<String, [gpui::EntityId; 2]>,
}

impl Mods {
    pub fn new(cx: &mut App) -> Self {
        herdr_shell::init(cx);
        apply_theme(cx);
        // One runtime per process: the first Mods makes it.
        let runtime = runtime().or_else(|| {
            let made = ShellRuntime::new_with_components(cx, crate::embed::components()).map_err(|e| eprintln!("managr: mods are off: {e:#}")).ok();
            set_runtime(made.clone());
            made
        });
        Mods { runtime, watchers: Default::default(), roots: Default::default(), props: Default::default(), view_ids: Default::default() }
    }

    /// Loads a mod as a view, kept as `key` (one mod can be loaded
    /// once per place), told where it is through `props`, inside a host
    /// that is trusted or not (`host_trusted`: Managr itself is): a
    /// built-in inside a mod of yours runs untrusted and capped
    /// (privileged::Caller::capped, MAN-37).
    pub fn load_under(&mut self, name: &str, key: &str, props: serde_json::Value, host_trusted: bool, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let cell = std::rc::Rc::new(std::cell::RefCell::new(props));
        self.props.insert(key.to_string(), cell.clone());
        if let Some(v) = newer_spec(name) {
            eprintln!("managr: mod {name} is written for spec {v}, newer than this Managr's {}.{}", SPEC.0, SPEC.1);
        }
        // Yours that import `managr/ui` get this Managr's copy beside them
        // (folder.rs, place_ui); the bundle's built-ins have it from
        // bundle.sh, and the repo's (a build run from the repo) get it here.
        let placed = if is_yours(name) { place_ui_if_yours(&dir(name)) } else { place_ui_if_repo_builtin(&dir(name)) };
        if let Err(e) = placed {
            eprintln!("managr: mod {name}: {e}");
        }
        // One whose app id another mod has isn't used (id_clash).
        let clash = id_clash(name).map(|other| id_clash_message(name, &other));
        let loaded = match clash {
            Some(why) => Err(why),
            None => {
                let yours = is_yours(name).then_some(name);
                let trusted = trusted_under(name, host_trusted);
                if is_trusted(name) && !trusted {
                    eprintln!("managr: {name} is drawn inside a mod of yours, so it runs without Managr's permissions or its own");
                }
                policy(name, key, cell, host_trusted).map_err(|e| e.to_string()).and_then(|policy| self.load_from(name, key, dir(name), policy, yours, trusted, window, cx))
            }
        };
        // Yours get `<name>.error` in the mods folder while they fail.
        match &loaded {
            Err(e) => report_error(name, Some(e)),
            Ok(_) => {
                report_error(name, None);
                self.watch_render(name, key, cx);
            }
        }
        loaded
    }

    /// Writes a mod's `.error` when its view throws while drawing, and
    /// clears it when it draws again, checked each second for as long as
    /// that copy stays loaded. Only for yours (report_error decides).
    fn watch_render(&self, name: &str, key: &str, cx: &mut App) {
        if !is_yours(name) {
            return;
        }
        let Some(root) = self.roots.get(key).map(|r| r.downgrade()) else { return };
        let name = name.to_string();
        cx.spawn(async move |cx| {
            let mut last: Option<String> = None;
            loop {
                cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
                let Some(error) = cx.update(|cx| root.upgrade().map(|r| build_error(&r, cx))) else { break };
                if error != last {
                    report_error(&name, error.as_deref());
                    last = error;
                }
            }
        })
        .detach();
    }

    /// Loads a mod embedded in the one `managr check` checks, as the check
    /// loads that one: from `dir` (a scratch copy when it must be), with
    /// the check's inert module and a throwaway store, no watcher, no
    /// `.error`, nothing read from settings.
    pub fn load_for_check(&mut self, name: &str, key: &str, dir: PathBuf, store: &std::path::Path, props: serde_json::Value, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let runtime = self.runtime.as_ref().ok_or("mods are off")?;
        let cell = std::rc::Rc::new(std::cell::RefCell::new(props));
        herdr_shell::policy::set_default(check_policy_with(name, &dir, cell.clone(), store).map_err(|e| e.to_string())?);
        let root = runtime.try_load(dir, window, cx).map_err(|e| format!("{e:#}"))?;
        root.update(cx, |r, cx| r.set_fit_content(true, cx));
        self.props.insert(key.to_string(), cell);
        self.keep_root(name, key, &root, false, cx);
        Ok(root.into())
    }

    /// A loaded mod's root, by its key.
    pub fn root(&self, key: &str) -> Option<gpui::Entity<herdr_shell::ShellRoot>> {
        self.roots.get(key).cloned()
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
        let store = crate::paths::storage_for_writes().join(format!("herdr-{name}.json"));
        let policy = Policy::new()
            .with_application(format!("managr.herdr.{name}"))
            .with_capabilities(Capabilities::new().read_roots([dir.clone(), crate::herdr_compat::home()]).storage(true))
            .with_shared_storage_path(store)
            .with_host_module(crate::herdr_compat::module())
            .map_err(|e| e.to_string())?;
        self.load_from(&format!("herdr:{name}"), &format!("herdr:{name}"), dir, policy, None, false, window, cx)
    }

    /// Loads mod `mod_name` from `dir`, kept as `name` (its key). `yours`: the mod's
    /// name when it's one of yours, whose failed reloads write its `.error`.
    fn load_from(&mut self, mod_name: &str, name: &str, dir: PathBuf, policy: Policy, yours: Option<&str>, trusted: bool, window: &mut Window, cx: &mut App) -> Result<AnyView, String> {
        let runtime = self.runtime.as_ref().ok_or("mods are off")?;
        herdr_shell::policy::set_default(policy);
        let root = runtime.try_load(dir.clone(), window, cx).map_err(|e| format!("{e:#}"))?;
        // As tall as the mod draws, not the size of its parent: a popover
        // grows to fit what's in it.
        root.update(cx, |r, cx| r.set_fit_content(true, cx));
        // Edits show up without restarting, as with herdr's mods. One
        // watcher per loaded copy: loading it again replaces it.
        if let Some(mod_name) = yours {
            let task = watch::start(mod_name, dir, runtime, &root, window, cx);
            self.watchers.insert(name.to_string(), Watching::Own(task));
        } else {
            match runtime.watch(&root, window, cx) {
                Ok(watcher) => {
                    self.watchers.insert(name.to_string(), Watching::Herdr(watcher));
                }
                Err(e) => eprintln!("managr: mod {name} won't reload on edits: {e:#}"),
            }
        }
        self.keep_root(mod_name, name, &root, trusted, cx);
        Ok(root.into())
    }

    /// Keeps a loaded root by its key, and whether its views run trusted
    /// (VIEW_TRUST), in place of one loaded under that key before.
    fn keep_root(&mut self, mod_name: &str, key: &str, root: &gpui::Entity<herdr_shell::ShellRoot>, trusted: bool, cx: &App) {
        self.untrust(key);
        self.roots.insert(key.to_string(), root.clone());
        let ids = view_ids(root, cx);
        VIEW_TRUST.with_borrow_mut(|t| {
            for id in ids {
                t.insert(id, trusted);
            }
        });
        VIEW_MOD.with_borrow_mut(|t| {
            for id in ids {
                t.insert(id, (mod_name.to_string(), key.to_string()));
            }
        });
        self.view_ids.insert(key.to_string(), ids);
    }

    /// Forgets the trust of the root kept under `key`, about to go.
    fn untrust(&mut self, key: &str) {
        if let Some(ids) = self.view_ids.remove(key) {
            // try_with: also run as the thread ends (Drop), after it's gone.
            let _ = VIEW_TRUST.try_with(|t| {
                if let Ok(mut t) = t.try_borrow_mut() {
                    for id in ids {
                        t.remove(&id);
                    }
                }
            });
            let _ = VIEW_MOD.try_with(|t| {
                if let Ok(mut t) = t.try_borrow_mut() {
                    for id in ids {
                        t.remove(&id);
                    }
                }
            });
        }
    }

    /// Drops the mods loaded under keys starting with `prefix` (a closed
    /// window's embedded mods): their roots, props and watchers. Dropping a
    /// root cancels its timers and tasks (herdr-shell's ShellRoot).
    pub fn forget(&mut self, prefix: &str) {
        let gone: Vec<String> = self.roots.keys().filter(|k| k.starts_with(prefix)).cloned().collect();
        for key in gone {
            self.untrust(&key);
        }
        self.roots.retain(|k, _| !k.starts_with(prefix));
        self.props.retain(|k, _| !k.starts_with(prefix));
        self.watchers.retain(|k, _| !k.starts_with(prefix));
    }

    /// Drops one loaded mod by its key, as forget does.
    pub fn forget_key(&mut self, key: &str) {
        self.untrust(key);
        self.roots.remove(key);
        self.props.remove(key);
        self.watchers.remove(key);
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

impl Drop for Mods {
    fn drop(&mut self) {
        let keys: Vec<String> = self.view_ids.keys().cloned().collect();
        for key in keys {
            self.untrust(&key);
        }
    }
}

/// The policy a mod gets in `Managr check`: read its own folder, storage in
/// a throwaway file (`store`), and the `managr` module as a mod of yours
/// sees it, with verbs that act on the world inert (`checking()` is set).
pub fn check_policy(name: &str, dir: &std::path::Path, props: serde_json::Value, store: &std::path::Path) -> Result<Policy, HostError> {
    check_policy_with(name, dir, std::rc::Rc::new(std::cell::RefCell::new(props)), store)
}

/// check_policy, with props a host can change (an embedded mod's).
fn check_policy_with(name: &str, dir: &std::path::Path, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>, store: &std::path::Path) -> Result<Policy, HostError> {
    let caller = crate::privileged::Caller { name: name.to_string(), trusted: false, capped: false, embedded: false, dir: dir.to_path_buf() };
    Policy::new()
        .with_application(format!("managr.check.{}", name.replace(':', ".")))
        .with_capabilities(Capabilities::new().read_roots([dir.to_path_buf()]).storage(true))
        .with_shared_storage_path(store.to_path_buf())
        .with_host_module(module("managr", caller, props))
}

/// Why a loaded mod's view last failed to draw, if it did.
fn build_error(root: &gpui::Entity<herdr_shell::ShellRoot>, cx: &App) -> Option<String> {
    let view = root.read(cx).content().clone().downcast::<herdr_shell::ScriptView>().ok()?;
    view.read(cx).build_error().map(String::from)
}

/// What a mod may do: read its own folder, keep its own storage, and use
/// the `managr` module. No network, no running programs. Built-in mods may
/// also write the clipboard (Preferences' Copy buttons), and so may a mod
/// you add that declares "clipboard" with a `why`, decided when it loads.
/// No mod may read it.
fn policy(name: &str, key: &str, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>, host_trusted: bool) -> Result<Policy, HostError> {
    let mut caller = caller_under(name, host_trusted);
    // Embedded in another mod's window (embed.rs keys): not its window to
    // close (MAN-39).
    caller.embedded = is_embedded_key(key);
    // A built-in drawn inside a mod of yours never writes the clipboard.
    let clipboard = !caller.capped && crate::privileged::may_write_clipboard(caller.trusted, &capabilities_with_why_in(&dir(name)));
    let store = crate::paths::storage_for_writes().join(store_file(key));
    Policy::new()
        .with_application(format!("managr.{}", key.replace(':', ".")))
        .with_capabilities(Capabilities::new().read_roots([dir(name)]).storage(true).clipboard_write(clipboard))
        .with_shared_storage_path(store)
        .with_host_module(module("managr", caller, props))
}

/// The `managr` module a mod gets when it loads in Managr. Trusted or
/// yours, decided now, for as long as it stays loaded.
fn load_module(name: &str, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> HostModule {
    module("managr", caller_under(name, true), props)
}

/// Who a mod is when it loads inside a host trusted or not (MAN-37).
pub(crate) fn caller_under(name: &str, host_trusted: bool) -> crate::privileged::Caller {
    let trusted = trusted_under(name, host_trusted);
    crate::privileged::Caller { name: name.to_string(), trusted, capped: is_trusted(name) && !trusted, embedded: false, dir: dir(name) }
}

/// Whether a loaded copy's key is one `Mod()` keeps it under (embed.rs):
/// drawn inside another mod's window, not in a tile or surface of its own.
pub(crate) fn is_embedded_key(key: &str) -> bool {
    key.starts_with("embed:")
}

/// A loaded copy's storage file name, from its key: only letters, digits,
/// `.`, `_` and `-` (everything else, `/` included, is `-`), and never
/// `..`, so a key a mod picks (`Mod(name, key)`) can't name a file outside
/// storage/.
pub(crate) fn store_file(key: &str) -> String {
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '-' }).collect();
    format!("{}.json", safe.replace("..", "--"))
}

/// The policy herdr's runtime describes a mod's modules from when it writes
/// the mod's `gpui-kit.d.ts`: the same `managr` module it gets in Managr
/// (Preferences' has more in it), without its folder or storage.
pub(super) fn editor_policy(name: &str) -> Result<Policy, HostError> {
    Policy::new().with_host_module(load_module(name, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_embedded_mod_is_never_trusted_beyond_its_host() {
        // A built-in: trusted under Managr or a built-in, capped under yours.
        if is_trusted("calendar") {
            let under_managr = caller_under("calendar", true);
            assert!(under_managr.trusted && !under_managr.capped);
            let under_yours = caller_under("calendar", false);
            assert!(!under_yours.trusted && under_yours.capped);
            assert!(trusted_under("calendar", true) && !trusted_under("calendar", false));
        }
        // A mod you add: never trusted, and its own capabilities apply
        // wherever it's drawn (it isn't capped).
        for host in [true, false] {
            let yours = caller_under("not-a-built-in-mod", host);
            assert!(!yours.trusted && !yours.capped, "host trusted {host}");
        }
        // A key can't name a store outside storage/.
        for key in ["embed:1:yours/../../settings", "../x", "a/b", "..", "embed:1:cal"] {
            let f = store_file(key);
            assert!(!f.contains('/') && !f.contains(".."), "{key}: {f}");
        }
        assert_eq!(store_file("embed:1:cal"), "embed-1-cal.json");
        assert_eq!(store_file("rail"), "rail.json");
        // Not loaded as a mod: not trusted.
        assert_eq!(view_trusted(gpui::EntityId::from(u64::MAX)), None);
    }
}
