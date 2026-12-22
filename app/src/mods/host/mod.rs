//! The `managr` host module: what a mod can read and do. Split by area;
//! each part registers its functions.

mod app;
mod helpers;
mod preferences;
mod provider;
mod signals;
mod surfaces;
mod windows;

pub use provider::send as send_request;
pub use windows::{shared, unshare_from};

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

/// What mods asked for since the last time this was asked.
pub fn take_requests() -> Vec<Request> {
    std::mem::take(&mut *REQUESTS.lock().unwrap())
}

pub(super) fn module(id: &str, caller: crate::privileged::Caller, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> HostModule {
    let name = caller.name.clone();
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
        });
    let m = app::register(m);
    let m = signals::register(m);
    let m = surfaces::register(m);
    let m = windows::register(m, name.clone());
    let m = provider::register(m, name.clone());
    // The embedded window engine's calls: the built-in spaces provider's.
    let engine = provider::gets_engine(&name, caller.trusted);
    let m = if engine { provider::register_engine(m, name.clone()) } else { m };
    let m = helpers::register(m, caller);
    let m = if preferences { preferences::register(m) } else { m };
    let mut declarations = DECLARATIONS.replacen("declare module \"managr\"", &format!("declare module \"{id}\""), 1);
    if engine && let Some(end) = declarations.rfind('}') {
        declarations.insert_str(end, ENGINE_DECLARATIONS);
    }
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
        for (name, trusted) in [("rail", true), ("spaces", true), ("spaces", false), (PREFERENCES, true), ("not-a-mod", false)] {
            let m = built(name, trusted);
            m.validate().unwrap_or_else(|e| panic!("{name} (trusted {trusted}): {e}"));
            assert!(m.has("request") && m.has("provider") && m.has("nextRequest"), "{name}");
        }
    }

    #[test]
    fn only_the_built_in_spaces_provider_gets_the_engine() {
        assert!(built("spaces", true).has("switchSpace"));
        assert!(built("spaces", true).has("spaces"));
        // A copy of yours, or any other mod: none of the engine's calls.
        for m in [built("spaces", false), built("rail", true), built("apps", true)] {
            for f in ["spaces", "switchSpace", "moveWindowToSpace", "focusWindow", "managed", "setManaged"] {
                assert!(!m.has(f), "{f}");
            }
        }
    }
}
