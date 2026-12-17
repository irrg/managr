//! Calls macOS asks permission for (AppleScript, tabs, calendar events,
//! window pictures, menu bar items), made for a mod. A built-in mod's run
//! in Managr with Managr's permissions; yours run in your mod's helper app
//! (broker.rs), with its own. Either way the mod must declare what it
//! uses (`capabilities` in its mod.json), or the call is refused.

use std::time::Duration;

use serde_json::Value;

/// The mod making calls, as it was loaded.
#[derive(Clone, Debug)]
pub struct Caller {
    pub name: String,
    /// Built in and not overridden (mods::is_trusted, decided at load).
    pub trusted: bool,
    /// The folder it was loaded from, whose mod.json says what it uses.
    pub dir: std::path::PathBuf,
}

/// Every capability name a mod can declare, besides `automation:<bundle id>`.
#[cfg(test)]
pub const NAMES: &[&str] = &["menuBar", "menuBarHiding", "screenRecording", "calendar", "automation:*"];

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
        "menuBarItems" | "pressItem" | "itemMenu" | "runMenuEntry" => Need::Capability("menuBar".into()),
        _ => Need::Nothing,
    }
}

/// Ok if `declared` covers what the request needs, else why not.
pub fn check(name: &str, declared: &[String], request: &Value) -> Result<(), String> {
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

/// Makes a call for `caller`: checked against what it declares, then done
/// with Managr's permissions (trusted) or in its helper (yours). Blocks;
/// call it off the main thread.
pub fn call(caller: &Caller, request: Value, timeout: Option<Duration>) -> Result<Value, String> {
    check(&caller.name, &declared(caller.trusted, &crate::mods::capabilities_with_why_in(&caller.dir)), &request)?;
    if caller.trusted { crate::broker::call_managr(request, timeout) } else { crate::broker::call_within(&caller.name, request, timeout) }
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
        assert!(check("m", &caps(&["automation:com.apple.Music"]), &json!({ "op": "appleScript" })).is_ok());
        assert!(check("m", &caps(&["calendar"]), &json!({ "op": "appleScript" })).is_err());
        assert!(check("m", &[], &json!({ "op": "menuBarItems" })).is_err());
        // Yours need a why; built-ins don't.
        let list = vec![("calendar".to_string(), None), ("menuBar".to_string(), Some("Shows items".to_string()))];
        assert_eq!(declared(false, &list), vec!["menuBar"]);
        assert_eq!(declared(true, &list), vec!["calendar", "menuBar"]);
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
    fn imports_are_read() {
        assert_eq!(imports("import { a, tabs as t } from \"managr\";\nimport { x } from \"./y.js\";"), vec!["a", "tabs"]);
    }
}
