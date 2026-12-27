//! One mod drawn inside another: `Mod(name, key, props)` from the
//! `managr-ui` module is an element showing mod `name` inline, in the same
//! window, sized like any element. A container (the Rail as a mod) is a mod
//! that lays out others this way and draws nothing else of its own.
//!
//! ```js
//! import { Mod } from "managr-ui";
//! div().w(40).h(40).child(Mod("calendar", "cal", JSON.stringify({ size: "icon" })))
//! ```
//!
//! An embedded mod is kept by its window and key, so it keeps its state while
//! the container redraws; changed props reach it as `props()`. It loads on
//! the frame after it first appears (not while its container is drawing).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui::{AnyElement, AnyView, App, IntoElement, ParentElement, Styled, Window, div};
use herdr_shell::{
    ArgumentDescriptor, ArgumentSchema, COMPONENT_REGISTRY_API_VERSION, ComponentArgument, ComponentDescriptor,
    ComponentMaterializer, ComponentPayload, ComponentRegistry, ConstructorDescriptor, FrozenComponentRegistry,
    MaterializeRequest,
};

use crate::{mods, palette};

pub const MODULE: &str = "managr-ui";

#[derive(Clone)]
struct Args {
    name: String,
    key: String,
    props: serde_json::Value,
}

/// The elements Managr adds to mods' vocabulary.
pub fn components() -> FrozenComponentRegistry {
    let built = (|| {
        let mut registry = ComponentRegistry::new(COMPONENT_REGISTRY_API_VERSION, MODULE).ok()?;
        let args = vec![
            ArgumentDescriptor::new("name", ArgumentSchema::String),
            ArgumentDescriptor::new("key", ArgumentSchema::Optional(Box::new(ArgumentSchema::String))),
            ArgumentDescriptor::new("props", ArgumentSchema::Optional(Box::new(ArgumentSchema::String))),
        ];
        let constructor = ConstructorDescriptor::new("Mod", args, |a| {
            let text = |i: usize| -> Option<String> {
                match a.get(i)? {
                    ComponentArgument::String(s) => Some(s.clone()),
                    ComponentArgument::Optional(Some(b)) => match &**b {
                        ComponentArgument::String(s) => Some(s.clone()),
                        _ => None,
                    },
                    _ => None,
                }
            };
            let name = text(0).ok_or("Mod needs a mod name")?;
            let key = text(1).unwrap_or_else(|| name.clone());
            let props = match text(2) {
                Some(p) => serde_json::from_str(&p).map_err(|e| format!("Mod props aren't JSON: {e}"))?,
                None => serde_json::json!({}),
            };
            Ok(ComponentPayload::new(Args { name, key, props }))
        });
        registry
            .register(
                ComponentDescriptor::new("ModView", Arc::new(Embed))
                    .with_constructors(vec![constructor])
                    .with_methods(Vec::new()),
            )
            .ok()?;
        registry.freeze().ok()
    })();
    built.unwrap_or_else(|| {
        eprintln!("managr: Mod() is unavailable: its component didn't register");
        FrozenComponentRegistry::default()
    })
}

struct Embed;

impl ComponentMaterializer for Embed {
    fn materialize(&self, mut request: MaterializeRequest<'_>) -> anyhow::Result<AnyElement> {
        let args = request.payload().downcast_ref::<Args>().cloned().ok_or_else(|| anyhow::anyhow!("Mod: bad payload"))?;
        let inner = request.with_window_app(|window, cx| Ok(view(args, window, cx)))?;
        request.finish(div().relative().child(inner))
    }
}

thread_local! {
    static HOST: RefCell<Option<mods::Mods>> = const { RefCell::new(None) };
    /// By window and key: the mod's name, and its view or why it didn't load.
    static VIEWS: RefCell<HashMap<String, (String, Result<AnyView, String>)>> = RefCell::default();
    /// The mods a host of yours was refused, logged once each.
    static REFUSED: RefCell<std::collections::HashSet<String>> = RefCell::default();
    /// By the same ids: the host that embeds each, the mod at the top of
    /// the window (the rail, not the apps group inside it), for hosted().
    static BY: RefCell<HashMap<String, String>> = RefCell::default();
    /// The surfaces each mod has opened since Managr started (a popover,
    /// a menu, a drag's ghost): by opener, the mods drawn in them.
    static SURFACES: RefCell<std::collections::BTreeMap<String, std::collections::BTreeSet<String>>> = RefCell::default();
    /// What publish_hosted() wrote last.
    static PUBLISHED: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
}

/// The host drawing now (the mod calling `Mod()`): itself, or, when it's
/// embedded too, the host it's in. None for a view no mod was loaded as.
fn drawing_host(window: &Window) -> Option<String> {
    let (name, key) = mods::view_mod(window.current_view())?;
    if mods::is_embedded_key(&key) {
        return Some(BY.with_borrow(|b| b.get(&key).cloned()).unwrap_or(name));
    }
    Some(name)
}

/// Notes that mod `opener` opened a surface showing mod `name`.
pub fn note_surface(opener: &str, name: &str) {
    if opener != name {
        SURFACES.with_borrow_mut(|s| s.entry(opener.to_string()).or_default().insert(name.to_string()));
    }
}

/// Which mods each host shows, by host name, each list sorted: those it
/// has embedded now and that loaded, and those in the surfaces it (or a
/// mod embedded in it) has opened since Managr started. The hosts in this
/// process (Managr's rail and popovers; a tile's are its own).
pub fn hosted() -> std::collections::BTreeMap<String, Vec<String>> {
    let mut out: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    VIEWS.with_borrow(|v| {
        BY.with_borrow(|by| {
            for (id, (name, r)) in v {
                if let (Some(host), Ok(_)) = (by.get(id), r)
                    && host != name
                {
                    out.entry(host.clone()).or_default().insert(name.clone());
                }
            }
        })
    });
    // A surface's opener, or the host it's embedded in (the apps group's
    // drag ghost is the rail's).
    let host_of = |opener: &str| out.iter().find(|(_, held)| held.contains(opener)).map(|(h, _)| h.clone()).unwrap_or_else(|| opener.to_string());
    let surfaces: Vec<(String, String)> = SURFACES.with_borrow(|s| s.iter().flat_map(|(o, names)| names.iter().map(|n| (o.clone(), n.clone()))).collect());
    let placed: Vec<(String, String)> = surfaces.into_iter().map(|(o, n)| (host_of(&o), n)).collect();
    for (host, name) in placed {
        if host != name {
            out.entry(host).or_default().insert(name);
        }
    }
    out.into_iter().map(|(k, v)| (k, v.into_iter().collect())).collect()
}

/// Where hosted() is left for Preferences, a process of its own.
pub fn hosted_file() -> std::path::PathBuf {
    crate::mods::support().join("hosted.json")
}

/// Leaves hosted() for Preferences (`hostedMods()`) when it changed, with
/// this process's id, so a file left by a Managr that quit reads as
/// nothing. Managr's own process only, each second.
pub fn publish_hosted() {
    let value = serde_json::json!({ "pid": std::process::id(), "hosts": hosted() });
    if PUBLISHED.with_borrow(|p| p.as_ref() == Some(&value)) {
        return;
    }
    let _ = std::fs::create_dir_all(crate::mods::support());
    match crate::settings::write_atomic(&hosted_file(), &value.to_string()) {
        Ok(()) => PUBLISHED.with_borrow_mut(|p| *p = Some(value)),
        Err(e) => eprintln!("managr: can't leave Preferences the mods hosts hold: {e}"),
    }
}

/// What publish_hosted() left, if the Managr that left it still runs:
/// `{ host: [mod, …] }`.
pub fn read_hosted() -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(hosted_file()).ok()?;
    hosted_if_running(&text, |pid| unsafe { libc::kill(pid, 0) == 0 })
}

/// The hosts in a hosted.json's text, if `alive` says its process runs.
fn hosted_if_running(text: &str, alive: impl Fn(i32) -> bool) -> Option<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let pid = i32::try_from(v.get("pid")?.as_u64()?).ok()?;
    (pid > 0 && alive(pid)).then(|| v.get("hosts").cloned()).flatten().filter(|h| h.is_object())
}

/// Whether a mod may be drawn embedded: switched on (Preferences › Mods),
/// as routes already need. herdr's own mods aren't Managr's to switch.
/// In `managr check`, every mod is on (a fresh Managr's, no settings read),
/// and herdr's mods, which live in your herdr folder, aren't loaded.
fn allowed(name: &str) -> bool {
    if mods::checking() {
        return !name.starts_with("herdr:");
    }
    name.starts_with("herdr:") || mods::is_enabled(name)
}

/// What a host may embed (MAN-37). A trusted host (built in, drawn by
/// Managr or inside built-ins only) embeds any mod that's on; its built-ins
/// run trusted. Inside a mod of yours, built-ins run capped (no Managr
/// permissions, none of their own), and Preferences, setup and herdr's
/// own mods aren't drawn at all: they act for you on a click, and the host
/// would pick their props and draw around them.
fn refused_inside_yours(name: &str) -> bool {
    name == mods::PREFERENCES || name == crate::setup::MOD || name.starts_with("herdr:")
}

/// The key an embedded mod is kept under. A host of yours has keys of its
/// own, so it can never reach (or push props into) a mod a trusted host
/// embedded in the same window under the same key.
fn embed_id(window_id: u64, key: &str, host_trusted: bool) -> String {
    if host_trusted { format!("embed:{window_id}:{key}") } else { format!("embed:{window_id}:yours/{key}") }
}

/// Whether the mod drawing now (the one calling `Mod()`) runs trusted:
/// the script view being rendered, as Managr loaded it. Unknown is not.
fn host_trusted(window: &Window) -> bool {
    mods::view_trusted(window.current_view()).unwrap_or(false)
}

fn view(args: Args, window: &mut Window, cx: &mut App) -> AnyElement {
    // A mod's name, never a path (`../x`).
    if !mods::mod_name_ok(args.name.strip_prefix("herdr:").unwrap_or(&args.name)) {
        return div().text_xs().text_color(palette::p().fg).child(format!("{:?} isn't a mod's name", args.name)).into_any_element();
    }
    // A check is inert and untrusted throughout: its keys stay as they are.
    let trusted = mods::checking() || host_trusted(window);
    if !trusted && refused_inside_yours(&args.name) {
        // Once per mod, not each frame.
        if REFUSED.with_borrow_mut(|r| r.insert(args.name.clone())) {
            eprintln!("managr: a mod of yours can't embed {}: it's drawn only by Managr", args.name);
        }
        return div().into_any_element();
    }
    let id = embed_id(window.window_handle().window_id().as_u64(), &args.key, trusted);
    if let Some(host) = drawing_host(window)
        && BY.with_borrow(|b| b.get(&id) != Some(&host))
    {
        BY.with_borrow_mut(|b| b.insert(id.clone(), host));
    }
    let mut props = args.props.clone();
    if let Some(p) = props.as_object_mut() {
        p.entry("place").or_insert("embedded".into());
    }
    // Switched off: nothing drawn, and a copy loaded before goes (its timers
    // with it), after this frame. Switched on again, it loads afresh.
    if !allowed(&args.name) {
        if VIEWS.with_borrow(|v| v.contains_key(&id)) {
            window.defer(cx, move |_, _| unload(&[id]));
        }
        return div().into_any_element();
    }
    // Kept under this key for another mod (a host that drew a different
    // mod under the same key): never reused, or the host would get that
    // mod's view and push props into it. Unloaded after this frame, then
    // this one loads (MAN-39).
    let cached = VIEWS.with_borrow(|v| v.get(&id).map(|(name, r)| (name.clone(), r.clone())));
    if let Some((other, _)) = &cached
        && *other != args.name
    {
        window.defer(cx, move |_, _| unload(&[id]));
        return div().into_any_element();
    }
    match cached.map(|(_, r)| r) {
        Some(Ok(view)) => {
            // Changed props after this frame, not while the container draws.
            window.defer(cx, {
                let id = id.clone();
                move |_, cx| {
                    HOST.with_borrow_mut(|h| {
                        if let Some(h) = h.as_mut() {
                            h.set_props(&id, props, cx);
                        }
                    })
                }
            });
            view.into_any_element()
        }
        Some(Err(e)) if e == "loading" => div().into_any_element(),
        // In the rail, a mod that didn't load shows its icon (the error is
        // in the log): an item's place keeps its shape. Elsewhere, why.
        Some(Err(e)) => match (props.get("place").and_then(|p| p.as_str()), mods::icon(&args.name)) {
            (Some("rail"), Some(icon)) if crate::assets::has_icon(&icon) => {
                let side = props.get("icon").and_then(|v| v.as_f64()).unwrap_or(40.) as f32;
                div()
                    .size(gpui::px(side))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::assets::icon(&icon).size(gpui::px((side / 2.).round())).text_color(palette::p().muted))
                    .into_any_element()
            }
            _ => div().text_xs().text_color(palette::p().fg).child(format!("{}: {e}", args.name)).into_any_element(),
        },
        None => {
            // Marked so it loads once, then loaded after this frame.
            VIEWS.with_borrow_mut(|v| v.insert(id.clone(), (args.name.clone(), Err("loading".into()))));
            window.defer(cx, move |window, cx| {
                let loaded = HOST.with_borrow_mut(|h| {
                    let host = h.get_or_insert_with(|| mods::Mods::new(cx));
                    // Sized by its content: the container sizes the element
                    // around it, and the mod draws to `props().width`.
                    // One of herdr's own mods (herdr's Asks panel).
                    // In `managr check`, as the checked mod is loaded: inert,
                    // with samples, kept from the world (check.rs).
                    if mods::checking() {
                        return crate::check::embedded(&args.name, &id).and_then(|(dir, store)| host.load_for_check(&args.name, &id, dir, &store, props, window, cx));
                    }
                    match args.name.strip_prefix("herdr:") {
                        Some(name) => host.load_herdr_mod(name, window, cx),
                        None => host.load_under(&args.name, &id, props, trusted, window, cx),
                    }
                });
                if let Err(e) = &loaded {
                    eprintln!("managr: embedded mod {}: {e}", args.name);
                }
                // Switched off while it loaded: dropped at the next sweep.
                VIEWS.with_borrow_mut(|v| v.insert(id, (args.name, loaded)));
                window.refresh();
            });
            div().into_any_element()
        }
    }
}

/// In `managr check`: each embedded mod that has loaded or failed to
/// (not one still loading), by key: its name, key and root or why it
/// didn't load.
pub fn checked() -> Vec<(String, String, Result<gpui::Entity<herdr_shell::ShellRoot>, String>)> {
    let mut out: Vec<_> = VIEWS.with_borrow(|v| {
        v.iter()
            .filter(|(_, (_, r))| !matches!(r, Err(e) if e == "loading"))
            .map(|(id, (name, r))| {
                let key = id.splitn(3, ':').nth(2).unwrap_or(id).to_string();
                let root = r.clone().and_then(|_| HOST.with_borrow(|h| h.as_ref().and_then(|h| h.root(id))).ok_or_else(|| "not loaded".to_string()));
                (name.clone(), key, root)
            })
            .collect()
    });
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Draws every embedded mod again (the appearance changed).
pub fn refresh_all(cx: &mut App) {
    HOST.with_borrow(|h| {
        if let Some(h) = h {
            h.refresh_all(cx);
        }
    });
}

/// Unloads the embedded mods that were switched off since they loaded
/// (Preferences › Mods applies within a second), wherever they are, even
/// in a container that no longer draws them: their timers stop, and what
/// they shared goes (a spaces provider's `spaces.current`, so the rail's
/// "here" falls back at once). Run each second.
pub fn sweep() {
    let off: Vec<String> = VIEWS.with_borrow(|v| v.iter().filter(|(_, (name, _))| !allowed(name)).map(|(id, _)| id.clone()).collect());
    if !off.is_empty() {
        unload(&off);
    }
}

/// Unloads embedded mods by id, and clears what the switched-off ones
/// among them shared. Not while the host is busy (a mod loading): they
/// stay listed, for the next sweep.
fn unload(ids: &[String]) {
    HOST.with(|h| {
        let Ok(mut h) = h.try_borrow_mut() else { return };
        let mut gone = Vec::new();
        VIEWS.with_borrow_mut(|v| {
            for id in ids {
                if let Some((name, _)) = v.remove(id) {
                    gone.push(name);
                }
                BY.with_borrow_mut(|b| b.remove(id));
            }
        });
        if let Some(h) = h.as_mut() {
            for id in ids {
                h.forget_key(id);
            }
        }
        gone.sort();
        gone.dedup();
        for name in gone.iter().filter(|n| !allowed(n)) {
            mods::unshare_from(name);
        }
    });
}

/// Forgets the mods embedded in a window that closed, and unloads them.
pub fn forget_window(window_id: u64) {
    let prefix = format!("embed:{window_id}:");
    VIEWS.with_borrow_mut(|v| v.retain(|k, _| !k.starts_with(&prefix)));
    BY.with_borrow_mut(|b| b.retain(|k, _| !k.starts_with(&prefix)));
    // And the mods themselves, or each popover opened leaves its embedded
    // mods (and their timers) running.
    // Not while the host is busy (a mod closing its window as it loads):
    // then they stay, as before.
    HOST.with(|h| {
        if let Ok(mut h) = h.try_borrow_mut()
            && let Some(h) = h.as_mut()
        {
            h.forget(&prefix);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_json_reads_only_while_its_managr_runs() {
        let text = r#"{ "pid": 42, "hosts": { "rail": ["apps", "trash"] } }"#;
        assert_eq!(hosted_if_running(text, |p| p == 42), Some(serde_json::json!({ "rail": ["apps", "trash"] })));
        assert_eq!(hosted_if_running(text, |_| false), None);
        assert_eq!(hosted_if_running(r#"{ "pid": 0, "hosts": {} }"#, |_| true), None);
        assert_eq!(hosted_if_running("nope", |_| true), None);
    }

    #[test]
    fn a_host_of_yours_embeds_neither_preferences_nor_setup_nor_herdrs_mods() {
        for name in [mods::PREFERENCES, crate::setup::MOD, "herdr:asks"] {
            assert!(refused_inside_yours(name), "{name}");
        }
        for name in ["calendar", "apps", "wifi", "my-mod"] {
            assert!(!refused_inside_yours(name), "{name}");
        }
    }

    #[test]
    fn a_host_of_yours_keeps_its_embedded_mods_apart() {
        // The same key in the same window: two mods, so a host of yours
        // can't push props into one a trusted host embedded.
        assert_eq!(embed_id(7, "cal", true), "embed:7:cal");
        assert_ne!(embed_id(7, "cal", false), embed_id(7, "cal", true));
        assert!(embed_id(7, "cal", false).starts_with("embed:7:"), "forget_window still finds it");
        // Both are embedded: not a window of their own (MAN-39).
        assert!(mods::is_embedded_key(&embed_id(7, "cal", true)) && mods::is_embedded_key(&embed_id(7, "cal", false)));
        assert!(!mods::is_embedded_key("surface:3:rail") && !mods::is_embedded_key("tile:0:wifi"));
    }
}
