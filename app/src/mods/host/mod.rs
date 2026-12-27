//! The `managr` host module: what a mod can read and do. Split by area;
//! each part registers its functions.

mod app;
mod helpers;
mod preferences;
mod provider;
mod setup;
mod signals;
mod surfaces;
mod windows;

pub use windows::unshare_from;

use super::*;

/// What a mod asked Managr itself to do: open Preferences, open a mod as
/// a tile, quit. The rail carries these out.
#[derive(Clone, Debug)]
pub enum Request {
    /// Preferences, at a page of it when given one (`"ai"`: New Mod with
    /// AI…).
    Preferences(Option<String>),
    OpenTile(String),
    Quit,
    /// The setup card, at a step when given one (setup.rs).
    Setup(Option<String>),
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

/// Opens setup on Managr's next tick, as a mod's openSetup() does: for a
/// tile's request over Managr's socket (broker.rs).
pub fn open_setup_later(step: Option<String>) {
    request(Request::Setup(step));
}

/// What mods asked for since the last time this was asked.
pub fn take_requests() -> Vec<Request> {
    std::mem::take(&mut *REQUESTS.lock().unwrap())
}

/// Ok if `caller` may use Managr's own fact or verb `op`, else the
/// refusal (privileged::host_allowed).
pub(super) fn gate(caller: &crate::privileged::Caller, op: &str) -> Result<(), HostError> {
    crate::privileged::host_allowed(caller, op).map_err(HostError::new)
}

pub(super) fn module(id: &str, caller: crate::privileged::Caller, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>) -> HostModule {
    build(id, caller, props, checking())
}

/// In a check, what mods may still call as they would in Managr: facts
/// that ask no permission and write nothing.
const CHECK_SAFE: &[&str] = &[
    "checking", "props", "theme", "screens", "pointer", "surface", "modTitle", "modLength", "hasIcon", "zoneTime", "appName", "tileOf", "openSurfaceKey",
    "checkSettings",
];

/// The facts that answer with samples in a check (mods/README.md section
/// 9): small fixed values, each object marked `sample: true`, never what's
/// on this Mac. One that needs a capability is refused without it, as in
/// Managr.
pub const SAMPLED: &[&str] = &["apps", "windows", "wifiInfo", "networkRates", "events"];

/// `apps()` in a check: three apps, marked samples.
fn sample_apps() -> serde_json::Value {
    serde_json::json!([
        { "name": "Finder", "bundle": "com.apple.finder", "icon": "", "active": false, "hidden": false, "helper": false, "sample": true },
        { "name": "Safari", "bundle": "com.apple.Safari", "icon": "", "active": true, "hidden": false, "helper": false, "sample": true },
        { "name": "Music", "bundle": "com.apple.Music", "icon": "", "active": false, "hidden": false, "helper": false, "sample": true },
    ])
}

/// The bundle id of a sampled app by its name (`Music`), for a check's
/// props: a popover checked for `{ "name": "Music" }` is Music's.
pub fn sample_bundle(name: &str) -> Option<String> {
    sample_apps().as_array()?.iter().find(|a| a["name"] == name).and_then(|a| a["bundle"].as_str()).map(String::from)
}

/// `route(bundle, place)` in a check: as a fresh Managr answers it (the
/// routes' defaults, every mod on), so a host shows what it would embed.
fn check_route(a: &herdr_shell::HostArguments) -> HostValue {
    let place = match a.string(1) {
        Ok("rail") => Place::Rail,
        Ok("popover") => Place::Popover,
        _ => return HostValue::Null,
    };
    a.string(0).ok().and_then(|bundle| crate::mods::default_for_app(bundle, place)).map(HostValue::Str).unwrap_or(HostValue::Null)
}

/// A sampled fact's answer in a check, for a mod declaring `declared`
/// (privileged::declared). None for a fact that isn't sampled.
fn sample(name: &str, args: &herdr_shell::HostArguments, mod_name: &str, declared: &[String]) -> Option<Result<HostValue, HostError>> {
    use serde_json::json;
    if !SAMPLED.contains(&name) {
        return None;
    }
    if let Err(e) = crate::privileged::check(mod_name, declared, &json!({ "op": name })) {
        return Some(Err(HostError::new(e)));
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or_default();
    let value = match name {
        "apps" => sample_apps(),
        "windows" => json!([
            { "id": 101, "pid": 501, "bundle": "com.apple.Safari", "app": "Safari", "title": "Sample page", "frame": { "x": 120, "y": 80, "width": 1200, "height": 800 }, "minimized": false, "focused": true, "sample": true },
            { "id": 102, "pid": 502, "bundle": "com.apple.finder", "app": "Finder", "title": "Sample folder", "frame": { "x": 200, "y": 160, "width": 800, "height": 500 }, "minimized": false, "focused": false, "sample": true },
        ]),
        // Addresses from the documentation range (RFC 5737). No name: a
        // mod you add never gets one (privileged::gets_wifi_name).
        "wifiInfo" => json!({
            "ssid": null, "rssi": -52, "noise": -90, "channel": 149, "band": "5", "width": 80, "txRate": 864, "security": "WPA3 Personal",
            "interface": "en0", "ip": "192.0.2.10", "router": "192.0.2.1", "sample": true,
        }),
        "networkRates" => json!({ "interface": "en0", "up": 12_000, "down": 250_000, "sample": true }),
        // Two meetings in the next hours and an all-day event at the start
        // of the range, those overlapping [from, to).
        "events" => {
            let from = args.number(0).unwrap_or(now);
            let to = args.number(1).unwrap_or(from + 86_400.);
            let hour = (now / 3600.).floor() * 3600.;
            let all = [
                json!({ "title": "Sample holiday", "start": from, "end": from + 86_400., "allDay": true, "calendar": "Sample", "color": "#34C759", "location": null, "sample": true }),
                json!({ "title": "Sample design review", "start": hour + 3600., "end": hour + 5400., "allDay": false, "calendar": "Sample", "color": "#0A84FF", "location": "Room 1", "sample": true }),
                json!({ "title": "Sample one-to-one", "start": hour + 3. * 3600., "end": hour + 4. * 3600., "allDay": false, "calendar": "Sample", "color": "#FF9F0A", "location": null, "sample": true }),
            ];
            let overlapping: Vec<_> = all.into_iter().filter(|e| e["start"].as_f64().unwrap_or(0.) < to && e["end"].as_f64().unwrap_or(0.) > from).collect();
            serde_json::Value::Array(overlapping)
        }
        _ => return None,
    };
    Some(Ok(json_to_host(&value)))
}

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
        "appOrder" | "signals" | "agents" => HostValue::Array(Vec::new()),
        // The launchable mods, every one on: a rail item's card shows its
        // Open as Window button, as in a fresh Managr.
        "tiles" => {
            let list: Vec<serde_json::Value> = crate::mods::launchable_fresh()
                .into_iter()
                .map(|(name, title)| serde_json::json!({ "name": name, "title": title, "popOut": crate::mods::pops_out(&name) }))
                .collect();
            json_to_host(&serde_json::Value::Array(list))
        }
        "asksWaiting" => HostValue::Bool(false),
        // Clear, so guarded buttons draw as they would once armed.
        "windowClear" => HostValue::Bool(true),
        "windowCoveredBy" => HostValue::Null,
        "windowFrame" => json_to_host(&serde_json::json!({ "x": 0, "y": 0, "width": 320, "height": 240 })),
        // Setup, as on a fresh Mac: no record, window access not allowed,
        // the Dock at the bottom (the setup mod's previews come from its
        // props in a check).
        "setupState" | "preferencesPage" => HostValue::Null,
        "windowAccess" => json_to_host(&serde_json::json!({
            "status": "denied", "page": "System & App Protection Override", "byHand": true,
            "url": crate::permissions::accessibility_url(), "sample": true,
        })),
        "dockEdge" => HostValue::Str("bottom".into()),
        // Icons aren't drawn in a check; null means "no icon" to a mod.
        // (Network facts, apps, windows and events have samples: sample().)
        "provider" | "frontWindow" | "appIcon" | "settingsProblem" | "themeProblem" => HostValue::Null,
        // Preferences' reads, as a fresh Managr with nothing set.
        "modSettings" => HostValue::Str(String::new()),
        "settingsChanged" => HostValue::Number(0.),
        // Preferences' pages, drawn with samples (each marked `sample`),
        // never what's on this Mac: a few mods, one needing a look; the
        // themes that ship; permissions in each state.
        "permissions" => json_to_host(&preferences_sample_permissions()),
        "modList" => json_to_host(&preferences_sample_mods()),
        // Nothing drawn in a check: Preferences reads the hosts' settings.
        "hostedMods" => HostValue::Null,
        "modDetail" => json_to_host(&preferences_sample_detail()),
        // The themes that ship (none of yours), the one the check uses
        // (`--theme`) picked.
        "themes" => json_to_host(&preferences::themes_json(&crate::theme::listing(std::path::Path::new("/nonexistent")), &crate::theme::current().name)),
        "skillStatus" => json_to_host(&serde_json::json!({ "state": "current", "path": "~/.claude/skills/managr/SKILL.md", "why": null, "sample": true })),
        "shotsAllowed" => HostValue::Bool(false),
        "cliStatus" => json_to_host(&serde_json::json!({ "state": "missing", "path": "~/.local/bin/managr", "onPath": true, "rcFile": "~/.zshrc", "line": "", "sample": true })),
        _ => return None,
    })
}

/// Preferences' mods in a check: samples, as the design draws them.
fn preferences_sample_mods() -> serde_json::Value {
    let one = |name: &str, title: &str, icon: &str, description: &str, enabled: bool, problem: Option<&str>| {
        serde_json::json!({
            "name": name, "title": title, "icon": icon, "description": description, "problem": problem, "fixed": false, "enabled": enabled,
            "builtIn": problem.is_none(), "yours": problem.is_some(), "launch": false, "host": false, "opens": [], "inTiles": false, "app": format!("{}{name}", crate::tile::TILE_PREFIX), "notes": [], "sample": true,
        })
    };
    // Launchable, as the built-in is: Opens as an app.
    let mut wifi = one("wifi", "Wi-Fi", "wifi", "Signal, addresses and traffic", true, None);
    wifi["launch"] = true.into();
    // The rail, a host (Part of Managr), and its apps group.
    let mut rail = one("rail", "Rail", "panel-right", "The bar at the screen's edge that holds the rest", true, None);
    rail["fixed"] = true.into();
    rail["host"] = true.into();
    serde_json::json!([
        rail,
        one("apps", "Apps", "app-window", "Apps you keep in the rail, and everything open", true, None),
        one("weather", "Weather", "cloud-sun", "Today's forecast", true, Some("Stopped: error on line 12")),
        one("calendar", "Calendar", "calendar", "Today's date and next event", true, None),
        wifi,
        one("trash", "Trash", "trash-2", "Shows when it isn't empty", false, None),
        one("music", "Music", "music", "What's playing, with play and skip", false, None),
    ])
}

/// One mod's page in a check (modDetail): a few settings, and two
/// capabilities, one high risk (a mod Managr has gets its own).
fn preferences_sample_detail() -> serde_json::Value {
    serde_json::json!({
        "schema": { "refresh": { "type": "number", "default": 2, "unit": "s", "min": 1, "title": "How often to read Wi-Fi" }, "bars": { "type": "boolean", "default": true, "title": "Show the traffic chart" }, "style": { "type": "choice", "options": ["bars", "line"], "default": "bars", "needs": "bars", "title": "How the chart is drawn" } },
        "values": { "refresh": 2, "bars": true, "style": "bars" },
        "capabilities": [
            { "name": "location", "why": "Shows your network's name. Managr doesn't use or store where you are." },
            { "name": "managrSettings", "why": "Saves the order you drag things into." },
        ],
        "sample": true,
    })
}

/// Preferences' permissions in a check: one of each state, as samples.
fn preferences_sample_permissions() -> serde_json::Value {
    let p = |key: &str, title: &str, why: &str, status: &str, used: &str| {
        serde_json::json!({
            "key": key, "title": title, "why": why, "ifNot": "", "status": status, "label": "", "settingsUrl": "x-apple.systempreferences:com.apple.preference.security?Privacy_",
            "needsRelaunch": false, "mods": [{ "title": used, "why": null }], "sample": true,
        })
    };
    serde_json::json!({
        "managr": [
            p("accessibility", "Window access", "Lists windows, brings them forward, shows badges.", "allowed", "Rail"),
            p("calendar", "Calendars", "Shows your next event.", "allowed", "Calendar"),
            p("automation:com.apple.finder", "Control Finder", "Reads one app's state.", "unknown", "Trash"),
            p("location", "Location", "Shows your network's name.", "denied", "Wi-Fi"),
            p("screenRecording", "Screen Recording", "Small pictures of your windows in popovers.", "not_asked", "Window preview"),
        ],
        "helpers": [],
        "unused": [],
        "sample": true,
    })
}

/// The module as a check sees it: the same functions (herdr checks names
/// against the declarations), each one that isn't a safe fact replaced. A
/// read of Managr's state answers as a fresh Managr; anything else (scripts,
/// raising windows, opening surfaces, writing settings, requests, helpers)
/// does nothing, says so on stderr, and returns null.
fn inert(m: HostModule, schema: serde_json::Value, mod_name: &str, declared: Vec<String>, provides: Option<String>) -> HostModule {
    let names: Vec<(String, bool)> = m.function_names().into_iter().map(|n| (n.to_string(), m.is_async(n))).collect();
    let mut m = m;
    let declared = std::sync::Arc::new(declared);
    for (name, is_async) in names {
        if CHECK_SAFE.contains(&name.as_str()) {
            continue;
        }
        // Managr's own facts and verbs a mod you add must declare: refused
        // without them, as in Managr (decision 0043).
        if crate::privileged::HOST_GATED.contains(&name.as_str())
            && let Err(e) = crate::privileged::check(mod_name, &declared, &serde_json::json!({ "op": name }))
        {
            m = if is_async {
                m.async_function(name, move |_| Err::<std::future::Ready<Result<HostValue, HostError>>, _>(HostError::new(e.clone())))
            } else {
                m.function(name, move |_| Err(HostError::new(e.clone())))
            };
            continue;
        }
        if name == "route" {
            m = m.function(name, |a| Ok(check_route(a)));
            continue;
        }
        // Writes only under its own name, the rail's keys and a provider's
        // as for a mod you add of this name (MAN-40): a built-in's own
        // writes of the rail's keys are dropped, as for your copy of it.
        if name == "share" {
            let who = mod_name.to_string();
            let provides = provides.clone();
            m = m.function(name, move |a| {
                let key = a.string(0)?;
                let clearing = matches!(a.get(1), None | Some(HostValue::Null));
                let copy = is_managrs_block(&who) && who != "managr";
                let kind = windows::reserved_kind(key);
                let sharer = windows::Sharer { name: &who, trusted: false, capped: false, provides: kind.filter(|k| provides.as_deref() == Some(*k)), copy, clearing };
                match windows::share_rule(key, &sharer) {
                    windows::ShareRule::Refuse(why) if !clearing => Err(HostError::new(format!("{who} is checked as a mod you added: {why}"))),
                    windows::ShareRule::Ignore(why) => {
                        eprintln!("check: {why}");
                        Ok(HostValue::Null)
                    }
                    _ => Ok(HostValue::Null),
                }
            });
            continue;
        }
        // Another mod's key, refused without `shared` as in Managr once
        // that mod shares it (decision 0043); nothing is shared in a check.
        if name == "shared" {
            let (who, declared) = (mod_name.to_string(), declared.clone());
            m = m.function(name, move |a| {
                let key = a.string(0)?;
                if !windows::readable_unshared(key, &who) {
                    crate::privileged::check(&who, &declared, &serde_json::json!({ "op": crate::privileged::READ_SHARED })).map_err(HostError::new)?;
                }
                Ok(HostValue::Null)
            });
            continue;
        }
        // Only Managr's own mods quit Managr (or hide it) and open setup,
        // whatever a mod declares: a check runs every mod as yours, so
        // they're refused, as in Managr for a mod you add (MAN-39).
        if let Some(what) = match name.as_str() {
            "quit" => Some("quit Managr"),
            "openSetup" => Some("open setup"),
            _ => None,
        } {
            let e = format!("{mod_name} is checked as a mod you added: only Managr's own mods {what}");
            m = m.function(name, move |_| Err(HostError::new(e.clone())));
            continue;
        }
        // Declared (refused above otherwise): never Managr itself.
        if matches!(name.as_str(), "quitApp" | "hideApp") {
            let (verb, who) = (name.clone(), mod_name.to_string());
            m = m.function(name, move |a| {
                if a.string(0).is_ok_and(crate::pin::is_managr) {
                    return Err(HostError::new(format!("{who} is checked as a mod you added: only Managr's own mods {verb} Managr")));
                }
                eprintln!("check: {verb}() does nothing during a check");
                Ok(HostValue::Null)
            });
            continue;
        }
        // Another mod's settings, refused without `shared` as in Managr
        // (MAN-39); the defaults otherwise, as a fresh Managr.
        if name == "settings" {
            let (who, declared, schema) = (mod_name.to_string(), declared.clone(), schema.clone());
            m = m.function(name, move |a| {
                if let Some(HostValue::Str(block)) = a.get(0)
                    && *block != who
                    && !is_managrs_block(block)
                {
                    crate::privileged::check(&who, &declared, &serde_json::json!({ "op": crate::privileged::READ_SETTINGS })).map_err(HostError::new)?;
                }
                // Another mod's block: its own schema's defaults, as a fresh
                // Managr has them (Preferences reads the rail's).
                if let Some(HostValue::Str(block)) = a.get(0)
                    && *block != who
                    && mod_name_ok(block)
                    && exists(block)
                {
                    let theirs = manifest(block).get("settings").cloned().unwrap_or_default();
                    return Ok(check_answer("settings", &theirs).unwrap_or(HostValue::Null));
                }
                Ok(check_answer("settings", &schema).unwrap_or(HostValue::Null))
            });
            continue;
        }
        // One mod's page in Preferences: the sample's settings, and what
        // the mod named declares when it's one Managr has (its mod.json).
        if name == "modDetail" {
            m = m.function(name, |a| {
                let mut detail = preferences_sample_detail();
                if let Ok(mod_name) = a.string(0)
                    && mod_name_ok(mod_name)
                    && exists(mod_name)
                {
                    let caps: Vec<serde_json::Value> = capability_reasons(mod_name).into_iter().map(|(c, why)| serde_json::json!({ "name": c, "why": why })).collect();
                    detail["capabilities"] = caps.into();
                }
                Ok(json_to_host(&detail))
            });
            continue;
        }
        if SAMPLED.contains(&name.as_str()) {
            let (fact, who, declared) = (name.clone(), mod_name.to_string(), declared.clone());
            m = if is_async {
                m.async_function(name, move |a| {
                    let got = sample(&fact, a, &who, &declared).unwrap_or(Ok(HostValue::Null));
                    Ok(async move { got })
                })
            } else {
                m.function(name, move |a| sample(&fact, a, &who, &declared).unwrap_or(Ok(HostValue::Null)))
            };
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
    settings_schema_in_field(dir, "settings").unwrap_or_default()
}

/// A field of a folder's mod.json.
fn settings_schema_in_field(dir: &std::path::Path, field: &str) -> Option<serde_json::Value> {
    std::fs::read_to_string(dir.join("mod.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|m| m.get(field).cloned())
}

fn build(id: &str, caller: crate::privileged::Caller, props: std::rc::Rc<std::cell::RefCell<serde_json::Value>>, checking: bool) -> HostModule {
    let name = caller.name.clone();
    // A check reads the checked folder's schema, not an installed mod's.
    let schema = checking.then(|| settings_schema_in(&caller.dir)).unwrap_or_default();
    // And what it declares, which samples are refused without (as yours).
    let declared = if checking { crate::privileged::declared(false, &capabilities_with_why_in(&caller.dir)) } else { Vec::new() };
    // Preferences' functions (other mods' settings, switches, copies,
    // relaunching) are only Preferences': any other mod could misuse them.
    // The built-in one, loaded by Managr (never inside a mod of yours,
    // MAN-37); a check sees them as stubs.
    let preferences = name == PREFERENCES && ((caller.trusted && !caller.capped) || checking);
    let caller_trusted = caller.trusted && !caller.capped;
    let m = HostModule::new(id)
        // True while `Managr check` loads the mod: skip side effects.
        .function("checking", move |_| Ok(HostValue::Bool(checking)))
        .function("props", move |_| Ok(json_to_host(&props.borrow())))
        // This mod's settings: its schema's defaults, then what you set in
        // settings.json.
        .function("settings", {
            let name = name.clone();
            let reader = caller.clone();
            move |a| {
                // Its own block, or another mod's (`settings("windows")`), with
                // that mod's defaults filled in.
                let block = match a.get(0) {
                    Some(HostValue::Str(b)) => b.clone(),
                    _ => name.clone(),
                };
                // Another mod's block: Managr's own are open; any other (a
                // mod of yours, its keys and tokens) needs `shared`, even
                // one `writes` lists, which takes no why (MAN-39).
                if block != name && !is_managrs_block(&block) {
                    gate(&reader, crate::privileged::READ_SETTINGS)?;
                }
                let schema = manifest(&block).get("settings").cloned().unwrap_or_default();
                Ok(json_to_host(&serde_json::Value::Object(crate::settings::values(&block, &schema))))
            }
        })
        .function("setSetting", {
            let name = name.clone();
            let caller = caller.clone();
            move |a| {
                let key = a.string(0)?.to_owned();
                let value = host_to_json(a.value(1)?);
                let block = match a.get(2) {
                    Some(HostValue::Str(b)) => b.clone(),
                    _ => name.clone(),
                };
                // Whether `managr shot` answers is Preferences' alone
                // (setShotsAllowed, decision 0047), even with managrSettings.
                if block == "managr" && key == crate::shot::SETTING {
                    return Err(HostError::new(format!("only Preferences turns managr.{key} on or off")));
                }
                if block != name && !may_write(&name, &block) {
                    return Err(HostError::new(format!("{name} may not write {block}'s settings: add \"{block}\" to \"writes\" in its mod.json")));
                }
                // Managr's own blocks (the rail's sections, routes and
                // hide_dock, popovers' routes, pinned apps, the theme): a
                // mod you add needs `managrSettings` too (decision 0043).
                // `managr` is never a mod's own, even one of yours named so.
                // A built-in drawn inside a mod of yours writes nothing.
                // A copy of yours of a built-in (rail, say) writes Managr's
                // block under its own name: it needs it too.
                if caller.capped || (is_managrs_block(&block) && (block != name || block == "managr" || !crate::privileged::is_trusted_now(&caller))) {
                    gate(&caller, crate::privileged::WRITE_MANAGR_SETTINGS)?;
                }
                crate::settings::try_set(&block, &key, value).map_err(HostError::new)?;
                Ok(HostValue::Null)
            }
        });
    let m = app::register(m, caller.clone());
    let m = signals::register(m, caller.clone());
    let m = surfaces::register(m, caller.clone());
    let m = windows::register(m, caller.clone());
    let m = provider::register(m, name.clone());
    let m = helpers::register(m, caller.clone());
    let m = setup::register(m, caller.clone());
    let m = if preferences { preferences::register(m) } else { m };
    // Asking macOS for window access and saving setup's record are only
    // the setup mod's.
    // The built-in one only: a mod of yours called setup doesn't get them.
    // A check sees them (as stubs that do nothing), for any folder it checks.
    let own_setup = name == crate::setup::MOD && (caller_trusted || checking);
    let m = if own_setup { setup::register_own(m) } else { m };
    let provides = checking.then(|| settings_schema_in_field(&caller.dir, "provides")).flatten().and_then(|p| p.as_str().map(String::from));
    let m = if checking { inert(m, schema, &name, declared, provides) } else { m };
    let mut declarations = DECLARATIONS.replacen("declare module \"managr\"", &format!("declare module \"{id}\""), 1);
    for (only, extra) in [(preferences, PREFERENCES_DECLARATIONS), (own_setup, SETUP_DECLARATIONS)] {
        // Inside the module's braces: before its last closing one.
        if only && let Some(end) = declarations.rfind('}') {
            declarations.insert_str(end, extra);
        }
    }
    m.declarations(declarations)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(name: &str, trusted: bool) -> HostModule {
        let caller = crate::privileged::Caller { name: name.into(), trusted, capped: false, embedded: false, dir: dir(name) };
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

    #[test]
    fn preferences_and_setup_drawn_inside_a_mod_of_yours_get_none_of_their_verbs() {
        let capped = |name: &str| {
            let caller = crate::privileged::Caller { name: name.into(), trusted: false, capped: true, embedded: false, dir: dir(name) };
            module("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)))
        };
        let prefs = capped(PREFERENCES);
        prefs.validate().unwrap();
        for f in ["modList", "setModEnabled", "saveModSettings", "removeMod", "resetPermissions", "relaunchManagr", "setShotsAllowed", "installSkill"] {
            assert!(!prefs.has(f), "{f}");
        }
        assert!(built(PREFERENCES, true).has("modList"));
        let setup = capped("setup");
        assert!(!setup.has("askWindowAccess") && !setup.has("saveSetupState"));
        // And writes nothing, not even its own block.
        let args = herdr_shell::HostArguments::new([HostValue::Str("side".into()), HostValue::Str("left".into())]);
        let e = setup.call("setSetting", &args).err().expect("refused");
        assert!(e.message().contains("inside a mod of yours"), "{}", e.message());
    }

    #[test]
    fn no_mod_turns_shots_on_through_set_setting() {
        // Refused before anything is written, Preferences and built-ins too:
        // only Preferences' setShotsAllowed does (decision 0047).
        for (name, trusted) in [(PREFERENCES, true), ("rail", true), ("my-mod", false)] {
            let m = built(name, trusted);
            let args = herdr_shell::HostArguments::new([HostValue::Str("allowShots".into()), HostValue::Bool(true), HostValue::Str("managr".into())]);
            let e = m.call("setSetting", &args).err().expect("refused");
            assert!(e.message().contains("only Preferences"), "{name}: {}", e.message());
        }
        assert!(built(PREFERENCES, true).has("setShotsAllowed") && built(PREFERENCES, true).has("shotsAllowed"));
        assert!(!built("rail", true).has("setShotsAllowed"));
    }

    #[test]
    fn a_copy_of_yours_named_rail_needs_managr_settings_for_its_own_block() {
        // Refused before anything is written.
        let dir = std::env::temp_dir().join(format!("managr-rail-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.json"), "{}").unwrap();
        let caller = crate::privileged::Caller { name: "rail".into(), trusted: false, capped: false, embedded: false, dir };
        let m = module("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)));
        let args = herdr_shell::HostArguments::new([HostValue::Str("hide_dock".into()), HostValue::Bool(true)]);
        let e = m.call("setSetting", &args).err().expect("refused");
        assert!(e.message().contains("managrSettings"), "{}", e.message());
    }

    #[test]
    fn only_setup_asks_for_window_access_and_saves_its_record() {
        for (name, trusted, own) in [("setup", true, true), ("setup", false, false), ("preferences", true, false), (PREFERENCES, true, false), ("my-mod", false, false)] {
            let m = built(name, trusted);
            m.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(m.has("windowAccess") && m.has("setupState") && m.has("openSetup"), "{name}");
            for f in ["askWindowAccess", "saveSetupState", "dockEdge"] {
                assert_eq!(m.has(f), own, "{name}: {f}");
            }
        }
        // In a check, setup's verbs do nothing (openSetup is refused: a
        // check runs it as yours).
        let m = checked("setup");
        let none = herdr_shell::HostArguments::new([]);
        assert!(m.call("openSetup", &none).is_err());
        for verb in ["askWindowAccess", "saveSetupState"] {
            assert!(matches!(m.call(verb, &none), Ok(HostValue::Null)), "{verb}");
        }
        assert!(matches!(m.call("setupState", &none), Ok(HostValue::Null)));
        assert_eq!(host_to_json(&m.call("windowAccess", &none).unwrap())["status"], "denied");
    }

    /// A mod you add in a scratch folder declaring `caps` (with a why),
    /// loaded in Managr (not a check), embedded or not.
    fn yours(tag: &str, caps: &[&str], embedded: bool) -> HostModule {
        let dir = std::env::temp_dir().join(format!("managr-host-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let list: Vec<serde_json::Value> = caps.iter().map(|c| serde_json::json!({ "name": c, "why": "x" })).collect();
        std::fs::write(dir.join("mod.json"), serde_json::json!({ "capabilities": list }).to_string()).unwrap();
        let caller = crate::privileged::Caller { name: format!("host-{tag}"), trusted: false, capped: false, embedded, dir };
        module("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)))
    }

    #[test]
    fn a_mod_you_add_never_quits_managr_opens_setup_or_closes_a_window_it_is_embedded_in() {
        let none = herdr_shell::HostArguments::new([]);
        // Whatever it declares (MAN-39).
        let m = yours("quit", &["controlApps", "windows", "shared", "managrSettings"], true);
        for (verb, says) in [("quit", "quit Managr"), ("openSetup", "open setup"), ("closeWindow", "a window of its own"), ("setVisible", "a window of its own"), ("setFrame", "a window of its own"), ("ignoreMouse", "a window of its own"), ("moveWindow", "a window of its own")] {
            let e = m.call(verb, &none).err().unwrap_or_else(|| panic!("{verb} refused"));
            assert!(e.message().contains(says), "{verb}: {}", e.message());
        }
        // Quitting Managr by its bundle id, with controlApps: refused too.
        let managr = herdr_shell::HostArguments::new([HostValue::Str(crate::pin::MANAGR.to_uppercase())]);
        assert!(m.call("quitApp", &managr).err().expect("refused").message().contains("quit Managr"));
        assert!(m.call("hideApp", &managr).err().expect("refused").message().contains("hide Managr"));
        // Setup, the rail or a popover as a tile of their own: never.
        for name in ["setup", "rail", "popover"] {
            assert!(m.call("openTile", &herdr_shell::HostArguments::new([HostValue::Str(name.into())])).is_err(), "{name}");
        }
        // A built-in drawn inside a mod of yours: the same.
        let capped = crate::privileged::Caller { name: "titlebar".into(), trusted: false, capped: true, embedded: true, dir: dir("titlebar") };
        let capped = module("managr", capped, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)));
        for verb in ["quit", "openSetup", "closeWindow"] {
            assert!(capped.call(verb, &none).is_err(), "{verb}");
        }
    }

    #[test]
    fn open_setup_takes_only_setups_steps() {
        if !crate::mods::is_trusted("preferences") {
            return;
        }
        let m = built("preferences", true);
        for bad in ["../x", "everything", ""] {
            let e = m.call("openSetup", &herdr_shell::HostArguments::new([HostValue::Str(bad.into())])).err().expect("refused");
            assert!(e.message().contains("isn't one of setup's steps"), "{bad}: {}", e.message());
        }
        assert!(m.call("openSetup", &herdr_shell::HostArguments::new([HostValue::Number(1.)])).is_err());
    }

    #[test]
    fn a_mod_you_add_reads_another_mods_settings_only_with_shared() {
        let block = |b: &str| herdr_shell::HostArguments::new([HostValue::Str(b.into())]);
        let bare = yours("settings-bare", &[], false);
        assert!(bare.call("settings", &herdr_shell::HostArguments::new([])).is_ok(), "its own");
        assert!(bare.call("settings", &block("rail")).is_ok(), "Managr's own block");
        assert!(bare.call("settings", &block("managr")).is_ok());
        let e = bare.call("settings", &block("someone-elses-mod")).err().expect("refused");
        assert!(e.message().contains("\"shared\""), "{}", e.message());
        assert!(yours("settings-shared", &["shared"], false).call("settings", &block("someone-elses-mod")).is_ok());
    }

    #[test]
    fn theme_is_each_mods_own_view_by_the_name_it_was_loaded_as() {
        // An embedded copy, a tile's or a popover's is loaded by its own
        // name (Mods::load), so a section's apps mod sees apps' overrides,
        // not the rail's that holds it. In a check too.
        let theme = crate::theme::resolve(
            "scoped",
            &crate::settings::parse(r##"{ "mods": { "rail": { "component": { "row": { "height": 40 } } }, "apps": { "component": { "row": { "height": 34 } } } } }"##).unwrap(),
        )
        .unwrap();
        crate::theme::TEST_CURRENT.set(Some(std::sync::Arc::new(theme)));
        let none = herdr_shell::HostArguments::new([]);
        let height = |m: &HostModule| host_to_json(&m.call("theme", &none).unwrap())["component"]["row"]["height"].clone();
        assert_eq!(height(&built("rail", true)), 40);
        assert_eq!(height(&built("apps", true)), 34);
        assert_eq!(height(&built("wifi", true)), 28);
        assert_eq!(height(&checked("apps")), 34);
        crate::theme::TEST_CURRENT.set(None);
    }

    fn checked(name: &str) -> HostModule {
        let caller = crate::privileged::Caller { name: name.into(), trusted: false, capped: false, embedded: false, dir: dir(name) };
        build("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)), true)
    }

    #[test]
    fn a_checks_module_has_the_same_functions_and_knows_it_is_checking() {
        for name in ["my-mod", PREFERENCES] {
            let m = checked(name);
            m.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
            // As Managr loads it: Preferences is always trusted.
            let live = built(name, name == PREFERENCES);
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
            // Refused in a check (asserted below), never reaching Managr.
            if CHECK_SAFE.contains(&name) || SAMPLED.contains(&name) || crate::privileged::HOST_GATED.contains(&name) || ["quit", "openSetup", "share", "shared"].contains(&name) {
                continue;
            }
            if m.is_async(name) {
                continue;
            }
            let got = m.call(name, &none);
            assert!(got.is_ok(), "{name} reached the real function: {:?}", got.err().map(|e| e.message().to_string()));
        }
        // Managr's own facts: refused undeclared (Preferences doesn't use
        // agents()), answered as a fresh Managr once declared (popover does).
        assert!(m.call("agents", &none).err().expect("refused").message().contains("\"agents\""));
        assert!(matches!(checked("popover").call("agents", &none), Ok(HostValue::Array(ref a)) if a.is_empty()));
        for verb in ["setSetting", "openSurface", "request", "setAppOrder", "relaunchManagr", "saveModSettings", "deleteHelper"] {
            assert!(matches!(m.call(verb, &none), Ok(HostValue::Null)), "{verb}");
        }
        // Quitting Managr and opening setup: refused, as for any mod you
        // add (a check runs every mod as yours; built-ins call them only on
        // a click) (MAN-39).
        for verb in ["quit", "openSetup"] {
            assert!(m.call(verb, &none).err().expect("refused").message().contains("only Managr's own mods"), "{verb}");
        }
        // Sharing, as a mod you add of that name (MAN-40): its own keys,
        // never the rail's or another mod's; a built-in's own rail keys are
        // dropped, as for your copy of it. Reading another's needs `shared`.
        let args = |k: &str, v: HostValue| herdr_shell::HostArguments::new([HostValue::Str(k.into()), v]);
        let on = || HostValue::Bool(true);
        let prefs_key = format!("{PREFERENCES}.page");
        assert!(matches!(m.call("share", &args(&prefs_key, on())), Ok(HostValue::Null)));
        assert!(m.call("share", &args("wifi.history", on())).err().expect("refused").message().contains("under its own name"));
        assert!(m.call("share", &args("lit", on())).err().expect("refused").message().contains("the rail's"));
        assert!(m.call("share", &args("spaces.current", on())).err().expect("refused").message().contains("provider"));
        assert!(matches!(m.call("share", &args("lit", HostValue::Null)), Ok(HostValue::Null)));
        let apps = checked("apps");
        assert!(matches!(apps.call("share", &args("app-drag", on())), Ok(HostValue::Null)));
        assert!(matches!(apps.call("share", &args("lit", on())), Ok(HostValue::Null)));
        assert!(matches!(checked("rail").call("share", &args("rail.frame", on())), Ok(HostValue::Null)));
        let key = |k: &str| herdr_shell::HostArguments::new([HostValue::Str(k.into())]);
        assert!(m.call("shared", &key("wifi.history")).err().expect("refused").message().contains("\"shared\""));
        for k in ["lit", "rail.frame", "spaces.current", prefs_key.as_str()] {
            assert!(matches!(m.call("shared", &key(k)), Ok(HostValue::Null)), "{k}");
        }
        // Raising windows and bringing apps forward: refused undeclared
        // (MAN-39), as Preferences uses neither.
        assert!(m.call("raiseWindow", &none).err().expect("refused").message().contains("\"windows\""));
        assert!(m.call("activateApp", &none).err().expect("refused").message().contains("\"controlApps\""));
        // Another mod's settings: Managr's own blocks are open; one of
        // yours needs `shared` (MAN-39).
        let block = |b: &str| herdr_shell::HostArguments::new([HostValue::Str(b.into())]);
        assert!(m.call("settings", &block("rail")).is_ok());
        assert!(m.call("settings", &block(PREFERENCES)).is_ok());
        assert!(m.call("settings", &block("my-notes")).err().expect("refused").message().contains("\"shared\""));
        assert!(matches!(m.call("modEnabled", &none), Ok(HostValue::Bool(true))));
        assert!(matches!(m.call("appOrder", &none), Ok(HostValue::Array(ref a)) if a.is_empty()));
        // Routes as a fresh Managr has them, whatever the settings say.
        let music = herdr_shell::HostArguments::new([HostValue::Str("com.apple.Music".into()), HostValue::Str("popover".into())]);
        assert!(matches!(m.call("route", &music), Ok(HostValue::Str(ref s)) if s == "music"));
        assert_eq!(sample_bundle("Music").as_deref(), Some("com.apple.Music"));
        assert_eq!(sample_bundle("Nope"), None);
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
        let caller = crate::privileged::Caller { name: "wifi".into(), trusted: true, capped: false, embedded: false, dir: dir("wifi") };
        let m = build("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)), true);
        assert!(m.is_async("publicIP"));
        let none = herdr_shell::HostArguments::new([]);
        let got = ready(m.begin("publicIP", &none).unwrap_or_else(|e| panic!("{}", e.message())));
        assert!(matches!(got, Ok(HostValue::Null)));
    }

    #[test]
    fn in_a_check_facts_answer_with_samples_marked_as_such() {
        let dir = std::env::temp_dir().join(format!("managr-samples-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let why = |n: &str| serde_json::json!({ "name": n, "why": "x" });
        std::fs::write(dir.join("mod.json"), serde_json::json!({ "capabilities": [why("network"), why("calendar"), why("windows")] }).to_string()).unwrap();
        let caller = crate::privileged::Caller { name: "sampled".into(), trusted: false, capped: false, embedded: false, dir: dir.clone() };
        let m = build("managr", caller, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)), true);
        let none = herdr_shell::HostArguments::new([]);
        let json = |v: HostValue| host_to_json(&v);
        for name in ["apps", "windows"] {
            let got = json(m.call(name, &none).unwrap_or_else(|e| panic!("{name}: {}", e.message())));
            let list = got.as_array().unwrap();
            assert!(!list.is_empty() && list.iter().all(|i| i["sample"] == true), "{name}: {got}");
        }
        let rates = json(m.call("networkRates", &none).unwrap());
        assert_eq!(rates["sample"], true);
        let info = json(ready(m.begin("wifiInfo", &none).unwrap()).unwrap());
        assert_eq!(info["sample"], true);
        assert!(info["ssid"].is_null(), "a mod you add never gets the name");
        assert!(info["ip"].as_str().unwrap().starts_with("192.0.2."), "documentation addresses only");
        // Events in the range asked for, and only those.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
        let day = herdr_shell::HostArguments::new([HostValue::Number(now - 3600.), HostValue::Number(now + 86_400.)]);
        let events = json(ready(m.begin("events", &day).unwrap()).unwrap());
        assert_eq!(events.as_array().unwrap().len(), 3, "{events}");
        assert!(events.as_array().unwrap().iter().all(|e| e["sample"] == true));
        let past = herdr_shell::HostArguments::new([HostValue::Number(now - 10. * 86_400.), HostValue::Number(now - 9.5 * 86_400.)]);
        let events = json(ready(m.begin("events", &past).unwrap()).unwrap());
        assert_eq!(events.as_array().unwrap().len(), 1, "only the all-day one: {events}");
        // Undeclared, refused as in Managr.
        let bare = crate::privileged::Caller { name: "bare".into(), trusted: false, capped: false, embedded: false, dir: dir.join("none") };
        let m = build("managr", bare, std::rc::Rc::new(std::cell::RefCell::new(serde_json::Value::Null)), true);
        let e = m.call("networkRates", &none).err().expect("refused");
        assert!(e.message().contains("\"network\""), "{}", e.message());
        assert!(m.begin("events", &day).err().is_some() || ready(m.begin("events", &day).unwrap()).is_err());
        assert!(m.call("apps", &none).is_ok(), "apps needs nothing");
        assert!(m.call("windows", &none).err().expect("refused").message().contains("\"windows\""));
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
