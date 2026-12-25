//! Calls macOS asks permission for (AppleScript, tabs, calendar events,
//! window pictures, the Wi-Fi network's name, the public IP address),
//! made for a mod, and which capability each call needs (network facts
//! too, which macOS doesn't guard). A built-in mod's run
//! in Managr with Managr's permissions; yours run in your mod's helper app
//! (broker.rs), with its own. Either way the mod must declare what it
//! uses (`capabilities` in its mod.json), or the call is refused.

use std::time::Duration;

use serde_json::Value;

/// The mod making calls, as it was loaded.
#[derive(Clone, Debug)]
pub struct Caller {
    pub name: String,
    /// Built in and not overridden (mods::is_trusted, decided at load),
    /// and not drawn inside a mod of yours.
    pub trusted: bool,
    /// Built in, but drawn inside a mod of yours (embedded with `Mod()`, a
    /// surface it opened, a stack of yours): that mod picks its props and
    /// draws around it, so it runs with neither Managr's permissions nor
    /// the capabilities its own mod.json declares (MAN-37).
    pub capped: bool,
    /// Drawn inside another mod's window (`Mod()`: a rail section, a
    /// popover's content): the window isn't its own to close (MAN-39).
    pub embedded: bool,
    /// The folder it was loaded from, whose mod.json says what it uses.
    pub dir: std::path::PathBuf,
}

/// Every capability name a mod can declare, besides `automation:<bundle id>`.
pub const NAMES: &[&str] = &[
    "screenRecording", "calendar", "location", "network", "publicIP", "clipboard", "automation:*", "runCode",
    // Facts and verbs Managr answers itself (MAN-36, decision 0043): a mod
    // you add needs these; built-ins pass (host_allowed).
    "windows", "badges", "signals", "agents", "controlApps", "shared", "managrSettings",
];

/// The `managr` functions Managr answers itself that a mod you add may
/// call only once it declares their capability (need() says which). In a
/// check they're refused the same way, built-ins included, so a copy of
/// one (Edit a Copy) declares what it uses.
pub const HOST_GATED: &[&str] = &[
    "windows", "raiseWindow", "dockBadges", "signals", "openSignal", "dismissSignal", "agents", "focusPane", "activateApp", "quitApp", "hideApp", "closeTile",
];

/// What reading another mod's `shared()` value needs (an `op` of no
/// function's name: `shared()` of public keys and your own needs nothing).
pub const READ_SHARED: &str = "readShared";
/// What writing a built-in mod's (or Managr's own) settings block needs.
pub const WRITE_MANAGR_SETTINGS: &str = "writeManagrSettings";
/// What reading another mod's settings block needs (`settings(block)`),
/// unless it's Managr's own or one `writes` lists (MAN-39).
pub const READ_SETTINGS: &str = "readSettings";

/// What a request needs declared: a capability, or (for AppleScript, whose
/// target can't be known) any automation entry.
#[derive(Debug, PartialEq)]
pub enum Need {
    Nothing,
    Capability(String),
    AnyAutomation,
}

/// What a request's `op` needs.
pub fn need(request: &Value) -> Need {
    let op = request.get("op").and_then(|o| o.as_str()).unwrap_or_default();
    let bundle = request.get("bundle").and_then(|b| b.as_str()).unwrap_or_default();
    match op {
        "appleScript" => Need::AnyAutomation,
        "tabs" | "focusTab" => Need::Capability(format!("automation:{bundle}")),
        "events" => Need::Capability("calendar".into()),
        "windowImage" => Need::Capability("screenRecording".into()),
        "wifiName" => Need::Capability("location".into()),
        // No macOS permission, but your connection's details and traffic.
        "wifiInfo" | "networkRates" => Need::Capability("network".into()),
        // No macOS permission, but a request to Cloudflare (0033).
        "publicIP" => Need::Capability("publicIP".into()),
        // Managr's own facts and verbs (MAN-36): window titles and the
        // Dock's badges (read with Managr's Accessibility), the signal bus
        // (whose actions run commands), herdr's agents, other apps.
        // Raising a window (and bringing its app forward) goes with
        // reading them (MAN-39).
        "windows" | "raiseWindow" => Need::Capability("windows".into()),
        "dockBadges" => Need::Capability("badges".into()),
        "signals" | "openSignal" | "dismissSignal" => Need::Capability("signals".into()),
        "agents" | "focusPane" => Need::Capability("agents".into()),
        // Bringing an app forward opens it if it isn't running: any app
        // on this Mac (MAN-39).
        "activateApp" | "quitApp" | "hideApp" | "closeTile" => Need::Capability("controlApps".into()),
        // Another mod's data: what it shares, and its settings (MAN-39).
        READ_SHARED | READ_SETTINGS => Need::Capability("shared".into()),
        WRITE_MANAGR_SETTINGS => Need::Capability("managrSettings".into()),
        _ => Need::Nothing,
    }
}

/// Ok if `declared` covers what the request needs, else why not.
pub fn check(name: &str, declared: &[String], request: &Value) -> Result<(), String> {
    check_with(name, declared, request, crate::script_check::bundle_id)
}

/// `check`, with `resolve` turning an app's name into its bundle id.
pub fn check_with(name: &str, declared: &[String], request: &Value, resolve: impl Fn(&str) -> Option<String>) -> Result<(), String> {
    if need(request) == Need::AnyAutomation {
        // Every app the script talks to must be declared.
        let source = request.get("source").and_then(|s| s.as_str()).unwrap_or_default();
        return crate::script_check::check(source, declared, resolve).map_err(|e| format!("{name}'s script was refused: {e}"));
    }
    let has = |c: &str| declared.iter().any(|d| d == c);
    let ok = match need(request) {
        Need::Nothing => true,
        Need::AnyAutomation => declared.iter().any(|d| d.starts_with("automation:")),
        Need::Capability(c) if c.starts_with("automation:") => has(&c) || has("automation:*"),
        Need::Capability(c) => has(&c),
    };
    if ok {
        return Ok(());
    }
    let wanted = match need(request) {
        Need::AnyAutomation => "\"automation:<bundle id>\" (or \"automation:*\")".to_string(),
        Need::Capability(c) => format!("\"{c}\""),
        Need::Nothing => String::new(),
    };
    Err(format!("{name} didn't declare {wanted}: add it to \"capabilities\" in its mod.json, with a \"why\" (mods you add need one)"))
}

/// What counts as declared: for your mods, only capabilities with a `why`.
pub fn declared(trusted: bool, list: &[(String, Option<String>)]) -> Vec<String> {
    list.iter().filter(|(_, why)| trusted || why.is_some()).map(|(n, _)| n.clone()).collect()
}

/// Whether a mod may write the clipboard (`cx.write_to_clipboard`, which
/// herdr's runtime gates by the policy's `clipboard_write`): a built-in one
/// (trusted), or one that declares "clipboard" with a `why`. Writing only:
/// no mod reads the clipboard.
pub fn may_write_clipboard(trusted: bool, list: &[(String, Option<String>)]) -> bool {
    trusted || declared(false, list).iter().any(|d| d == "clipboard")
}

/// Whether wifiInfo() includes the network's name for a mod: only a
/// built-in one (trusted now) that declares "location" too. The name is
/// read with Managr's Location, which isn't your mods' to use.
pub fn gets_wifi_name(trusted: bool, declared: &[String]) -> bool {
    trusted && declared.iter().any(|d| d == "location")
}

/// Refuses a built-in mod drawn inside a mod of yours (Caller::capped).
pub fn refuse_capped(caller: &Caller) -> Result<(), String> {
    if caller.capped {
        return Err(format!("{} is built in, and here it's drawn inside a mod of yours: it runs without Managr's permissions and without its own", caller.name));
    }
    Ok(())
}

/// Trusted when it loaded and still: a copy of yours made since (Edit a
/// Copy) takes Managr's permissions away at once, without a reload.
pub fn is_trusted_now(caller: &Caller) -> bool {
    caller.trusted && !caller.capped && crate::mods::is_trusted(&caller.name)
}

/// Ok only for a built-in mod drawn by Managr (trusted now): what no mod
/// you add may do with any capability, such as quitting Managr or opening
/// its setup card (MAN-39). `what` says what was refused.
pub fn trusted_only(caller: &Caller, what: &str) -> Result<(), String> {
    refuse_capped(caller)?;
    if is_trusted_now(caller) {
        return Ok(());
    }
    Err(format!("{} is a mod you added: only Managr's own mods {what}", caller.name))
}

/// Ok if `caller` may act on the window it's drawn in with `verb`
/// (`closeWindow()`, `setFrame()`, `setVisible()`, `ignoreMouse()`,
/// `moveWindow()`): a built-in drawn by Managr anywhere, any other mod
/// only in a window of its own (its tile or surface), never one it's
/// embedded in, such as the rail it's a section of (MAN-39).
pub fn own_window(caller: &Caller, verb: &str) -> Result<(), String> {
    if !caller.embedded || is_trusted_now(caller) {
        return Ok(());
    }
    Err(format!("{} is drawn inside another mod's window: {verb}() acts only on a window of its own (its tile or surface)", caller.name))
}

/// Ok if `caller` may close surface `id` (`closeSurface()`): a built-in
/// drawn by Managr any; any other mod only one it opened itself, never the
/// rail, a popover or another mod's (MAN-39). `opened_by` is who opened it
/// (surface::opened_by); None (not open) is fine: there's nothing to close.
pub fn may_close_surface(caller: &Caller, opened_by: Option<Option<String>>) -> Result<(), String> {
    if is_trusted_now(caller) {
        return Ok(());
    }
    match opened_by {
        None => Ok(()),
        Some(Some(by)) if by == caller.name => Ok(()),
        Some(_) => Err(format!("{} didn't open that surface: closeSurface() closes only surfaces a mod opened itself", caller.name)),
    }
}

/// A mod's capabilities with reasons from the mod.json in `dir`, read
/// again only when the file changed (host functions are called while
/// drawing, so not a read each time).
fn capabilities_now(dir: &std::path::Path) -> Vec<(String, Option<String>)> {
    type Seen = std::collections::HashMap<std::path::PathBuf, (Option<std::time::SystemTime>, u64, Vec<(String, Option<String>)>)>;
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let file = dir.join("mod.json");
    let meta = std::fs::metadata(&file).ok();
    let stamp = (meta.as_ref().and_then(|m| m.modified().ok()), meta.as_ref().map_or(0, |m| m.len()));
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_with(Default::default);
    if let Some((at, len, caps)) = seen.get(&file)
        && (*at, *len) == stamp
        && stamp.0.is_some()
    {
        return caps.clone();
    }
    let caps = crate::mods::capabilities_with_why_in(dir);
    seen.insert(file, (stamp.0, stamp.1, caps.clone()));
    caps
}

/// Ok if `caller` may use one of Managr's own facts or verbs (`op`, as
/// need() reads it): a built-in mod (trusted now) always; a mod you add
/// once it declares the capability with a `why` (decision 0043).
pub fn host_allowed(caller: &Caller, op: &str) -> Result<(), String> {
    refuse_capped(caller)?;
    if is_trusted_now(caller) {
        return Ok(());
    }
    check(&caller.name, &declared(false, &capabilities_now(&caller.dir)), &serde_json::json!({ "op": op }))
}

/// Makes a call for `caller`: checked against what it declares, then done
/// with Managr's permissions (trusted) or in its helper (yours). Blocks;
/// call it off the main thread.
pub fn call(caller: &Caller, request: Value, timeout: Option<Duration>) -> Result<Value, String> {
    refuse_capped(caller)?;
    let trusted = is_trusted_now(caller);
    check(&caller.name, &declared(trusted, &crate::mods::capabilities_with_why_in(&caller.dir)), &request)?;
    if trusted { crate::broker::call_managr(&caller.name, request, timeout) } else { crate::broker::call_within(&caller.name, request, timeout) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn caps(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn requests_need_their_capability() {
        assert_eq!(need(&json!({ "op": "events" })), Need::Capability("calendar".into()));
        assert_eq!(need(&json!({ "op": "tabs", "bundle": "com.apple.Safari" })), Need::Capability("automation:com.apple.Safari".into()));
        assert_eq!(need(&json!({ "op": "appleScript" })), Need::AnyAutomation);
        assert_eq!(need(&json!({ "op": "permissions" })), Need::Nothing);
    }

    #[test]
    fn undeclared_calls_are_refused() {
        let tabs = json!({ "op": "tabs", "bundle": "com.apple.Safari" });
        assert!(check("m", &caps(&["automation:com.apple.Safari"]), &tabs).is_ok());
        assert!(check("m", &caps(&["automation:*"]), &tabs).is_ok());
        let e = check("m", &caps(&["automation:com.google.Chrome"]), &tabs).unwrap_err();
        assert!(e.contains("automation:com.apple.Safari") && e.contains("capabilities"), "{e}");
        assert!(check("m", &[], &json!({ "op": "windowImage" })).is_err());
        assert!(check("m", &caps(&["screenRecording"]), &json!({ "op": "windowImage" })).is_ok());
        let music = |_: &str| Some("com.apple.Music".to_string());
        let play = json!({ "op": "appleScript", "source": "tell application \"Music\" to play" });
        assert!(check_with("m", &caps(&["automation:com.apple.Music"]), &play, music).is_ok());
        assert!(check_with("m", &caps(&["automation:com.apple.finder"]), &play, music).is_err());
        assert!(check_with("m", &caps(&["calendar"]), &play, music).is_err());
        assert!(check_with("m", &caps(&["automation:com.apple.Music"]), &json!({ "op": "appleScript" }), music).is_err());
        assert!(check("m", &[], &json!({ "op": "wifiName" })).is_err());
        assert!(check("m", &caps(&["location"]), &json!({ "op": "wifiName" })).is_ok());
        assert!(check("m", &caps(&["location"]), &json!({ "op": "wifiInfo" })).is_err());
        assert!(check("m", &caps(&["network"]), &json!({ "op": "wifiInfo" })).is_ok());
        assert!(check("m", &[], &json!({ "op": "networkRates" })).is_err());
        assert!(check("m", &caps(&["network"]), &json!({ "op": "networkRates" })).is_ok());
        // The public IP: its own capability, not network's.
        assert!(check("m", &[], &json!({ "op": "publicIP" })).is_err());
        assert!(check("m", &caps(&["network", "location"]), &json!({ "op": "publicIP" })).unwrap_err().contains("\"publicIP\""));
        assert!(check("m", &caps(&["publicIP"]), &json!({ "op": "publicIP" })).is_ok());
        let no_why = vec![("publicIP".to_string(), None)];
        assert!(check("m", &declared(false, &no_why), &json!({ "op": "publicIP" })).is_err());
        // Yours need a why; built-ins don't.
        let list = vec![("calendar".to_string(), None), ("screenRecording".to_string(), Some("Shows windows".to_string()))];
        assert_eq!(declared(false, &list), vec!["screenRecording"]);
        assert_eq!(declared(true, &list), vec!["calendar", "screenRecording"]);
        // Yours without a why: refused outright.
        let no_why = vec![("calendar".to_string(), None)];
        assert!(check("m", &declared(false, &no_why), &json!({ "op": "events" })).is_err());
        assert!(check("m", &declared(true, &no_why), &json!({ "op": "events" })).is_ok());
    }

    #[test]
    fn only_built_ins_with_location_get_the_wifi_name() {
        let both = vec![("network".to_string(), Some("Shows Wi-Fi".to_string())), ("location".to_string(), Some("Shows its name".to_string()))];
        assert!(gets_wifi_name(true, &declared(true, &both)));
        // Yours never, even declared with a why.
        assert!(!gets_wifi_name(false, &declared(false, &both)));
        assert!(!gets_wifi_name(true, &caps(&["network"])));
        // Yours without a why for network: refused outright.
        let no_why = vec![("network".to_string(), None)];
        assert!(check("m", &declared(false, &no_why), &json!({ "op": "networkRates" })).is_err());
        assert!(check("m", &declared(true, &no_why), &json!({ "op": "networkRates" })).is_ok());
    }

    /// The names a script imports from "managr".
    fn imports(code: &str) -> Vec<String> {
        let mut out = Vec::new();
        for part in code.split("import {").skip(1) {
            let Some((names, rest)) = part.split_once('}') else { continue };
            if rest.trim_start().starts_with("from \"managr\"") {
                out.extend(names.split(',').map(|n| n.split(" as ").next().unwrap_or_default().trim().to_string()));
            }
        }
        out
    }

    /// Every built-in mod declares what its scripts import (so enforcing
    /// for built-ins too breaks nothing).
    #[test]
    fn built_ins_declare_what_they_use() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
        for entry in std::fs::read_dir(&root).unwrap().flatten() {
            let dir = entry.path();
            if !dir.join("mod.json").is_file() {
                continue;
            }
            let name = dir.file_name().unwrap().to_string_lossy().into_owned();
            let declared: Vec<String> = crate::mods::capabilities_with_why_in(&dir).into_iter().map(|(n, _)| n).collect();
            for (c, why) in crate::mods::capabilities_with_why_in(&dir) {
                assert!(why.is_some(), "{name}: {c} has no why");
            }
            for c in &declared {
                assert!(NAMES.contains(&c.as_str()) || c.starts_with("automation:"), "{name}: unknown capability {c}");
            }
            let mut used = Vec::new();
            for f in std::fs::read_dir(&dir).unwrap().flatten() {
                if f.path().extension().is_some_and(|e| e == "js") {
                    used.extend(imports(&std::fs::read_to_string(f.path()).unwrap_or_default()));
                }
            }
            for op in used {
                // Scripts are checked one by one (script_check's tests).
                if op == "appleScript" {
                    assert!(declared.iter().any(|d| d.starts_with("automation:")), "{name} imports appleScript without automation");
                    continue;
                }
                // Tabs: every browser Managr reads.
                let bundles: Vec<&str> = if op == "tabs" || op == "focusTab" { crate::tabs::BROWSERS.to_vec() } else { vec![""] };
                for b in bundles {
                    let request = json!({ "op": op, "bundle": b });
                    assert!(check(&name, &declared, &request).is_ok(), "{name} imports {op} without declaring what it needs");
                }
            }
        }
    }

    #[test]
    fn the_clipboard_is_written_by_built_ins_and_mods_that_declare_it_with_a_why() {
        let with = vec![("clipboard".to_string(), Some("Copies the address you click.".to_string()))];
        let bare = vec![("clipboard".to_string(), None)];
        let other = vec![("network".to_string(), Some("x".to_string()))];
        assert!(may_write_clipboard(true, &[]));
        assert!(may_write_clipboard(false, &with));
        assert!(!may_write_clipboard(false, &bare), "a mod you add needs a why");
        assert!(!may_write_clipboard(false, &other));
        assert!(!may_write_clipboard(false, &[]));
    }

    /// A mod of yours in a scratch folder, declaring `caps` (each with a
    /// why unless it ends in `!`).
    fn yours_declaring(tag: &str, caps: &[&str]) -> Caller {
        let dir = std::env::temp_dir().join(format!("managr-gate-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let list: Vec<serde_json::Value> = caps
            .iter()
            .map(|c| match c.strip_suffix('!') {
                Some(bare) => json!(bare),
                None => json!({ "name": c, "why": "x" }),
            })
            .collect();
        std::fs::write(dir.join("mod.json"), json!({ "capabilities": list }).to_string()).unwrap();
        Caller { name: format!("gate-{tag}"), trusted: false, capped: false, embedded: false, dir }
    }

    #[test]
    fn managrs_own_facts_need_their_capability_from_mods_you_add() {
        let cases = [
            ("windows", "windows"),
            ("dockBadges", "badges"),
            ("signals", "signals"),
            ("openSignal", "signals"),
            ("dismissSignal", "signals"),
            ("agents", "agents"),
            ("focusPane", "agents"),
            ("quitApp", "controlApps"),
            ("hideApp", "controlApps"),
            ("closeTile", "controlApps"),
            ("activateApp", "controlApps"),
            ("raiseWindow", "windows"),
            (READ_SHARED, "shared"),
            (READ_SETTINGS, "shared"),
            (WRITE_MANAGR_SETTINGS, "managrSettings"),
        ];
        let none = yours_declaring("none", &[]);
        for (op, cap) in cases {
            assert_eq!(need(&json!({ "op": op })), Need::Capability(cap.into()), "{op}");
            assert!(NAMES.contains(&cap), "{cap} is a name check knows");
            let e = host_allowed(&none, op).unwrap_err();
            assert!(e.contains(&format!("\"{cap}\"")), "{op}: {e}");
            assert!(host_allowed(&yours_declaring(cap, &[cap]), op).is_ok(), "{op} with {cap}");
            // Declared without a why: not declared, for a mod you add.
            assert!(host_allowed(&yours_declaring(&format!("{cap}-bare"), &[&format!("{cap}!")]), op).is_err(), "{op} with a bare {cap}");
        }
        // Each gate is its own: windows doesn't open the signals.
        assert!(host_allowed(&yours_declaring("w", &["windows"]), "openSignal").is_err());
        // Every function gated in a check is one need() knows.
        for f in HOST_GATED {
            assert_ne!(need(&json!({ "op": f })), Need::Nothing, "{f}");
        }
        // A built-in (trusted now) passes without declaring.
        let rail = Caller { name: "rail".into(), trusted: true, capped: false, embedded: false, dir: crate::mods::builtin_dir().join("rail") };
        if crate::mods::is_trusted("rail") {
            assert!(host_allowed(&rail, "windows").is_ok());
        }
        // A mod you add with a built-in's name doesn't.
        let posing = Caller { name: "rail".into(), trusted: false, capped: false, embedded: false, dir: none.dir.clone() };
        assert!(host_allowed(&posing, "windows").is_err());
    }

    #[test]
    fn a_built_in_drawn_inside_a_mod_of_yours_gets_nothing() {
        // Its own mod.json declares windows and managrSettings (apps does),
        // but a host of yours picked its props: refused all the same.
        let capped = Caller { name: "apps".into(), trusted: false, capped: true, embedded: false, dir: crate::mods::builtin_dir().join("apps") };
        for op in ["windows", "signals", "agents", READ_SHARED, WRITE_MANAGR_SETTINGS] {
            let e = host_allowed(&capped, op).unwrap_err();
            assert!(e.contains("inside a mod of yours"), "{op}: {e}");
        }
        assert!(!is_trusted_now(&capped));
        assert!(call(&capped, json!({ "op": "events" }), None).unwrap_err().contains("inside a mod of yours"));
        // Even marked trusted by mistake: capped wins.
        let both = Caller { trusted: true, ..capped.clone() };
        assert!(!is_trusted_now(&both) && host_allowed(&both, "windows").is_err());
    }

    #[test]
    fn a_mod_you_add_closes_only_its_own_window_and_never_quits_managr() {
        let own = yours_declaring("own", &["controlApps"]);
        assert!(own_window(&own, "closeWindow").is_ok(), "its tile or surface");
        let section = Caller { embedded: true, ..own.clone() };
        assert!(own_window(&section, "setVisible").unwrap_err().contains("setVisible() acts only on a window of its own"));
        // Surfaces: only those it opened, never Managr's (the rail is 1).
        assert!(may_close_surface(&own, Some(Some(own.name.clone()))).is_ok());
        assert!(may_close_surface(&own, Some(None)).is_err(), "the rail, a popover");
        assert!(may_close_surface(&own, Some(Some("someone-else".into()))).is_err());
        assert!(may_close_surface(&own, None).is_ok(), "already closed");
        assert!(trusted_only(&own, "quit Managr").unwrap_err().contains("only Managr's own mods quit Managr"));
        // A built-in drawn by Managr, embedded (a rail section): it may.
        if crate::mods::is_trusted("titlebar") {
            let builtin = Caller { name: "titlebar".into(), trusted: true, capped: false, embedded: true, dir: crate::mods::builtin_dir().join("titlebar") };
            assert!(own_window(&builtin, "closeWindow").is_ok() && trusted_only(&builtin, "quit Managr").is_ok());
            assert!(may_close_surface(&builtin, Some(None)).is_ok());
        }
        // Capped (inside a mod of yours): neither.
        let capped = Caller { name: "titlebar".into(), trusted: false, capped: true, embedded: true, dir: crate::mods::builtin_dir().join("titlebar") };
        assert!(own_window(&capped, "closeWindow").is_err() && trusted_only(&capped, "quit Managr").is_err());
        assert!(may_close_surface(&capped, Some(None)).is_err());
    }

    #[test]
    fn a_changed_mod_json_is_read_again() {
        let caller = yours_declaring("edit", &[]);
        assert!(host_allowed(&caller, "windows").is_err());
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(caller.dir.join("mod.json"), json!({ "capabilities": [{ "name": "windows", "why": "Lists windows." }] }).to_string()).unwrap();
        assert!(host_allowed(&caller, "windows").is_ok());
        std::fs::write(caller.dir.join("mod.json"), json!({ "capabilities": [] }).to_string()).unwrap();
        assert!(host_allowed(&caller, "windows").is_err(), "taken away at once");
    }

    /// Built-ins that write Managr's own blocks say so, so a copy of one
    /// (Edit a Copy) keeps working.
    #[test]
    fn built_ins_writing_managrs_settings_declare_it() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
        for entry in std::fs::read_dir(&root).unwrap().flatten() {
            let Ok(text) = std::fs::read_to_string(entry.path().join("mod.json")) else { continue };
            let m: serde_json::Value = serde_json::from_str(&text).unwrap();
            let problems = crate::mods::problems(&m, true);
            assert!(!problems.iter().any(|p| p.contains("managrSettings")), "{}: {problems:?}", entry.path().display());
        }
    }

    #[test]
    fn imports_are_read() {
        assert_eq!(imports("import { a, tabs as t } from \"managr\";\nimport { x } from \"./y.js\";"), vec!["a", "tabs"]);
    }
}
