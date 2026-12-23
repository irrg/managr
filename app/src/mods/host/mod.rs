//! The `managr` host module: what a mod can read and do. Split by area;
//! each part registers its functions.

mod app;
mod helpers;
mod preferences;
mod provider;
mod signals;
mod surfaces;
mod windows;

pub use windows::unshare_from;

use super::*;

/// What a mod asked Managr itself to do: open Preferences, open a mod as
/// a tile, quit. The rail carries these out.
#[derive(Clone, Debug)]
pub enum Request {
    Preferences,
    OpenTile(String),
    Quit,
}

pub(super) static REQUESTS: std::sync::Mutex<Vec<Request>> = std::sync::Mutex::new(Vec::new());

pub(super) fn request(r: Request) {
    REQUESTS.lock().unwrap().push(r);
}

/// Opens a tile on Managr's next tick, as a mod's openTile() does: for
/// what isn't a mod (a managr:// link, open_url.rs).
pub fn open_tile_later(name: String) {
    request(Request::OpenTile(name));
}

/// What mods asked for since the last time this was asked.
pub fn take_requests() -> Vec<Request> {
    std::mem::take(&mut *REQUESTS.lock().unwrap())
}

pub(super) fn module(id: &str, caller: crate::privileged::Caller, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> HostModule {
    build(id, caller, props, checking())
}

/// In a check, what mods may still call as they would in Managr: facts
/// that ask no permission and write nothing.
const CHECK_SAFE: &[&str] = &[
    "checking", "props", "theme", "screens", "pointer", "surface", "modTitle", "modLength", "hasIcon", "zoneTime", "appName", "apps", "tileOf", "windows",
    "openSurfaceKey", "checkSettings",
];

/// In a check, what reads Managr's state (settings.json, state.json, other
/// mods) answers as a fresh Managr would, without reading it: settings are
/// the schema's defaults, every mod is on, nothing is shared or provided.
fn check_answer(name: &str, schema: &serde_json::Value) -> Option<HostValue> {
    Some(match name {
        "settings" => {
            let defaults: serde_json::Map<String, serde_json::Value> =
                schema.as_object().into_iter().flatten().filter_map(|(k, f)| Some((k.clone(), f.get("default")?.clone()))).collect();
            json_to_host(&serde_json::Value::Object(defaults))
        }
        "modEnabled" => HostValue::Bool(true),
        // agents() would start herdr-core's client (a process) on first call.
        "appOrder" | "tiles" | "signals" | "modList" | "agents" => HostValue::Array(Vec::new()),
        "asksWaiting" => HostValue::Bool(false),
        // Icons aren't drawn in a check; null means "no icon" to a mod.
        // Network facts too: no addresses or traffic reach a mod in a check.
        "shared" | "share" | "provider" | "route" | "frontWindow" | "appIcon" | "settingsProblem" | "themeProblem" | "wifiInfo" | "networkRates" => HostValue::Null,
        // Preferences' reads, as a fresh Managr with nothing set.
        "modSettings" => HostValue::Str(String::new()),
        "settingsChanged" => HostValue::Number(0.),
        "permissions" => json_to_host(&serde_json::json!({ "managr": [], "helpers": [], "unused": [] })),
        _ => return None,
    })
}

/// The module as a check sees it: the same functions (herdr checks names
/// against the declarations), each one that isn't a safe fact replaced. A
/// read of Managr's state answers as a fresh Managr; anything else (scripts,
/// raising windows, opening surfaces, writing settings, requests, helpers)
/// does nothing, says so on stderr, and returns null.
fn inert(m: HostModule, schema: serde_json::Value) -> HostModule {
    let names: Vec<(String, bool)> = m.function_names().into_iter().map(|n| (n.to_string(), m.is_async(n))).collect();
    let mut m = m;
    for (name, is_async) in names {
        if CHECK_SAFE.contains(&name.as_str()) {
            continue;
        }
        if let Some(answer) = check_answer(&name, &schema) {
            // The same kind as the real one: a promise stays a promise.
            m = if is_async {
                m.async_function(name, move |_| {
                    let answer = answer.clone();
                    Ok(async move { Ok(answer) })
                })
            } else {
                m.function(name, move |_| Ok(answer.clone()))
            };
            continue;
        }
        let warn = {
            let name = name.clone();
            move || eprintln!("check: {name}() does nothing during a check")
        };
        m = if is_async {
            m.async_function(name, move |_| {
                warn();
                Ok(async { Ok(HostValue::Null) })
            })
        } else {
            m.function(name, move |_| {
                warn();
                Ok(HostValue::Null)
            })
        };
    }
    m
}

/// The settings schema in a folder's mod.json, or null.
fn settings_schema_in(dir: &std::path::Path) -> serde_json::Value {
    std::fs::read_to_string(dir.join("mod.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|m| m.get("settings").cloned())
        .unwrap_or_default()
}

fn build(id: &str, caller: crate::privileged::Caller, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>, checking: bool) -> HostModule {
    let name = caller.name.clone();
    // A check reads the checked folder's schema, not an installed mod's.
    let schema = checking.then(|| settings_schema_in(&caller.dir)).unwrap_or_default();
    // Preferences' functions (other mods' settings, switches, copies,
    // relaunching) are only Preferences': any other mod could misuse them.
    let preferences = name == PREFERENCES;
    let m = HostModule::new(id)
        // True while `Managr check` loads the mod: skip side effects.
        .function("checking", move |_| Ok(HostValue::Bool(checking)))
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
        });
    let m = app::register(m);
    let m = signals::register(m);
    let m = surfaces::register(m);
    let m = windows::register(m, name.clone());
    let m = provider::register(m, name.clone());
    let m = helpers::register(m, caller);
    let m = if preferences { preferences::register(m) } else { m };
    let m = if checking { inert(m, schema) } else { m };
    let mut declarations = DECLARATIONS.replacen("declare module \"managr\"", &format!("declare module \"{id}\""), 1);
    if preferences {
        // Inside the module's braces: before its last closing one.
        if let Some(end) = declarations.rfind('}') {
            declarations.insert_str(end, PREFERENCES_DECLARATIONS);
        }
    }
    m.declarations(declarations)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(name: &str, trusted: bool) -> HostModule {
        let caller = crate::privileged::Caller { name: name.into(), trusted, dir: dir(name) };
        module("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)))
    }

    #[test]
    fn declarations_match_registrations_for_every_kind_of_mod() {
        for (name, trusted) in [("rail", true), ("my-spaces", false), (PREFERENCES, true), ("not-a-mod", false)] {
            let m = built(name, trusted);
            m.validate().unwrap_or_else(|e| panic!("{name} (trusted {trusted}): {e}"));
            assert!(m.has("request") && m.has("provider") && m.has("nextRequest"), "{name}");
        }
    }

    fn checked(name: &str) -> HostModule {
        let caller = crate::privileged::Caller { name: name.into(), trusted: false, dir: dir(name) };
        build("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)), true)
    }

    #[test]
    fn a_checks_module_has_the_same_functions_and_knows_it_is_checking() {
        for name in ["my-mod", PREFERENCES] {
            let m = checked(name);
            m.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
            let live = built(name, false);
            assert_eq!(m.function_names(), live.function_names(), "{name}");
            let none = herdr_shell::HostArguments::new([]);
            assert!(matches!(m.call("checking", &none), Ok(HostValue::Bool(true))));
            assert!(matches!(live.call("checking", &none), Ok(HostValue::Bool(false))));
        }
    }

    #[test]
    fn in_a_check_only_safe_facts_reach_managr() {
        // Every other function is replaced: called with no arguments, the
        // real ones would fail on their arguments or act (write settings,
        // kill a process, raise a window); the stand-ins answer at once.
        let m = checked(PREFERENCES);
        let none = herdr_shell::HostArguments::new([]);
        for name in m.function_names() {
            if CHECK_SAFE.contains(&name) {
                continue;
            }
            if m.is_async(name) {
                continue;
            }
            let got = m.call(name, &none);
            assert!(got.is_ok(), "{name} reached the real function: {:?}", got.err().map(|e| e.message().to_string()));
        }
        assert!(matches!(m.call("agents", &none), Ok(HostValue::Array(ref a)) if a.is_empty()));
        for verb in ["setSetting", "raiseWindow", "closeTile", "openSurface", "request", "activateApp", "quit", "setAppOrder", "relaunchManagr", "saveModSettings", "deleteHelper"] {
            assert!(matches!(m.call(verb, &none), Ok(HostValue::Null)), "{verb}");
        }
        assert!(matches!(m.call("modEnabled", &none), Ok(HostValue::Bool(true))));
        assert!(matches!(m.call("appOrder", &none), Ok(HostValue::Array(ref a)) if a.is_empty()));
    }

    /// Drives a future that's ready at once (a check's stand-ins are).
    fn ready<F: std::future::Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
            std::task::Poll::Ready(v) => v,
            std::task::Poll::Pending => panic!("not ready: it reached the real function"),
        }
    }

    #[test]
    fn in_a_check_the_public_ip_is_never_asked_for() {
        // Not a safe fact, and no fresh-Managr answer: the warning stand-in,
        // which answers null at once (the real one would wait on Cloudflare).
        assert!(!CHECK_SAFE.contains(&"publicIP"));
        assert!(check_answer("publicIP", &serde_json::Value::Null).is_none());
        let caller = crate::privileged::Caller { name: "wifi".into(), trusted: true, dir: dir("wifi") };
        let m = build("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)), true);
        assert!(m.is_async("publicIP"));
        let none = herdr_shell::HostArguments::new([]);
        let got = ready(m.begin("publicIP", &none).unwrap_or_else(|e| panic!("{}", e.message())));
        assert!(matches!(got, Ok(HostValue::Null)));
    }

    #[test]
    fn the_public_ip_is_refused_without_its_capability() {
        // "not-a-mod" isn't installed: it declares nothing, so the call is
        // refused before any request starts.
        let m = built("not-a-mod", false);
        let none = herdr_shell::HostArguments::new([]);
        let e = m.begin("publicIP", &none).err().expect("refused");
        assert!(e.message().contains("\"publicIP\""), "{}", e.message());
    }
}
