//! Setup (docs/design/2026-12-23/components.md §6, MAN-4): the `setup` mod
//! in a card beside the rail, with three steps (the rail's edge, window
//! access, the Dock), then Finished. It opens on first launch, from
//! Preferences › Rail › Open Setup, and from the gear while window access
//! was skipped.
//!
//! What it did is `setup` in state.json: `done` (Done, or an install that
//! was set up before setup existed), `later` (Set Up Later) and `windows`
//! (`"skipped"`: Not Now, or Set Up Later without window access; the gear
//! then shows a quiet dot until access is allowed). First launch means no
//! record at all; it's marked `first` at once, and a first run left before
//! Set Up Later or Done opens again. An existing install (rail settings, window access, or
//! anything in state.json already) is recorded as done without opening.

use serde_json::{Map, Value, json};

/// The setup mod's name.
pub const MOD: &str = "setup";
/// Its record in state.json.
const KEY: &str = "setup";

/// What launch does about setup.
#[derive(Debug, PartialEq, Eq)]
pub enum Launch {
    /// First launch on a fresh install: open it.
    Open,
    /// Set up before setup existed: record that, and leave it closed.
    Existing,
    /// Setup has a record: nothing.
    Nothing,
}

/// The verdict, from the record and what an existing install leaves:
/// rail settings, window access granted (any of it), or keys in
/// state.json.
pub fn verdict(record: Option<&Value>, has_rail_settings: bool, has_access: bool, has_state: bool) -> Launch {
    // Opened on a first launch and left (quit, a crash) before Set Up
    // Later or Done: still the first run, whatever that launch wrote.
    if let Some(r) = record.filter(|r| !r.is_null()) {
        let untouched = r.get("first") == Some(&Value::Bool(true)) && r.get("done").is_none() && r.get("later").is_none();
        return if untouched { Launch::Open } else { Launch::Nothing };
    }
    if has_rail_settings || has_access || has_state {
        return Launch::Existing;
    }
    Launch::Open
}

/// At launch, before anything else writes settings or state: whether to
/// open setup. An existing install is recorded as set up.
pub fn at_launch() -> bool {
    at_launch_with(crate::permissions::accessibility() != crate::permissions::Status::Denied)
}

fn at_launch_with(has_access: bool) -> bool {
    let record = crate::state::get(KEY);
    let has_rail = !crate::settings::get_block("rail").is_empty();
    let has_state = !crate::state::keys().is_empty();
    match verdict(record.as_ref(), has_rail, has_access, has_state) {
        Launch::Open => {
            // Marked at once: the migrations and setup itself write settings
            // and state, which would read as an existing install next time.
            if record.is_none() && let Err(e) = crate::state::try_set(KEY, json!({ "first": true, "at": now_ms() })) {
                eprintln!("managr: can't record setup: {e}");
            }
            true
        }
        Launch::Existing => {
            eprintln!("managr: set up before setup existed: recording it, so setup stays closed (Preferences › Rail › Open Setup opens it)");
            if let Err(e) = crate::state::try_set(KEY, json!({ "done": true, "existing": true, "at": now_ms() })) {
                eprintln!("managr: can't record setup: {e}");
            }
            false
        }
        Launch::Nothing => false,
    }
}

/// The record, or null before setup has run.
pub fn record() -> Value {
    crate::state::get(KEY).filter(Value::is_object).unwrap_or(Value::Null)
}

/// `patch` checked: only `done` and `later` (true or false) and `windows`
/// (`"skipped"` or null), else why not.
fn checked(patch: &Value) -> Result<Map<String, Value>, String> {
    let Some(p) = patch.as_object() else { return Err("saveSetupState takes an object".into()) };
    let mut out = Map::new();
    for (k, v) in p {
        let ok = match k.as_str() {
            "done" | "later" => v.is_boolean(),
            "windows" => v.is_null() || v.as_str() == Some("skipped"),
            _ => return Err(format!("setup's record has no {k:?}: only done, later and windows")),
        };
        if !ok {
            return Err(format!("setup's {k} can't be {v}"));
        }
        out.insert(k.clone(), v.clone());
    }
    Ok(out)
}

/// `patch` laid over the record (a key set to null goes).
fn merged(record: &Value, patch: Map<String, Value>) -> Value {
    let mut r = record.as_object().cloned().unwrap_or_default();
    for (k, v) in patch {
        if v.is_null() {
            r.remove(&k);
        } else {
            r.insert(k, v);
        }
    }
    r.insert("at".into(), now_ms().into());
    Value::Object(r)
}

/// Saves what setup did (state.json, atomically, under its lock).
pub fn save(patch: &Value) -> Result<(), String> {
    let patch = checked(patch)?;
    crate::state::try_set(KEY, merged(&record(), patch))
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_millis() as f64)
}

/// The Dock's edge, as the rail's `side` names edges: what
/// `com.apple.dock orientation` says, bottom when it says nothing.
pub fn dock_edge() -> &'static str {
    let out = std::process::Command::new("defaults").args(["read", "com.apple.dock", "orientation"]).output();
    edge_of(out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).as_deref())
}

fn edge_of(orientation: Option<&str>) -> &'static str {
    match orientation.map(str::trim) {
        Some("left") => "left",
        Some("right") => "right",
        _ => "bottom",
    }
}

/// The steps setup opens at (`openSetup(step)`): anything else is refused.
pub const STEPS: &[&str] = &["rail", "windows", "dock", "finished"];

/// Opens the setup card (at `step`, else where it starts), or leaves the
/// open one as it is when it's the same. It places itself beside the rail.
pub fn open(step: Option<String>, cx: &mut gpui::App) {
    let mut props = Map::new();
    if let Some(s) = step.filter(|s| STEPS.contains(&s.as_str())) {
        props.insert("step".into(), s.into());
    }
    let options = crate::surface::Options { key: Some(MOD.into()), props, ..Default::default() };
    crate::surface::open(MOD.into(), options, crate::surface::next_id(), cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_launch_is_no_record_on_a_fresh_install() {
        assert_eq!(verdict(None, false, false, false), Launch::Open);
        assert_eq!(verdict(Some(&Value::Null), false, false, false), Launch::Open);
        // Any trace of an earlier Managr: set up already.
        assert_eq!(verdict(None, true, false, false), Launch::Existing);
        assert_eq!(verdict(None, false, true, false), Launch::Existing);
        assert_eq!(verdict(None, false, false, true), Launch::Existing);
        // Ran before (done, or later): never again by itself.
        assert_eq!(verdict(Some(&json!({ "done": true })), false, false, false), Launch::Nothing);
        assert_eq!(verdict(Some(&json!({ "later": true })), false, false, false), Launch::Nothing);
        // A first run left before it was done opens again, though that
        // launch wrote rail settings and state.
        assert_eq!(verdict(Some(&json!({ "first": true })), true, false, true), Launch::Open);
        assert_eq!(verdict(Some(&json!({ "first": true, "later": true })), true, false, true), Launch::Nothing);
        assert_eq!(verdict(Some(&json!({ "first": true, "done": false })), true, false, true), Launch::Nothing);
    }

    #[test]
    fn a_fresh_install_opens_setup_and_records_nothing_until_it_runs() {
        let file = crate::settings::scratch("setup-fresh", "{}");
        assert!(at_launch_with(false));
        assert_eq!(record()["first"], true);
        // That launch's migrations and setup wrote settings and state, and
        // Managr quit before Done: it opens again.
        crate::state::set("named_apps", Value::Bool(true));
        std::fs::write(&file, r#"{ "rail": { "side": "bottom" } }"#).unwrap();
        assert!(at_launch_with(false), "a first run left half done opens again");
        save(&json!({ "later": true, "windows": "skipped" })).unwrap();
        assert!(!at_launch_with(false));
        assert_eq!(record()["windows"], "skipped");
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn an_existing_install_is_recorded_as_set_up() {
        // Rail settings, as Robb's settings.json has.
        let file = crate::settings::scratch("setup-existing", r#"{ "rail": { "side": "left" } }"#);
        assert!(!at_launch_with(false));
        assert_eq!(record()["done"], true);
        assert_eq!(record()["existing"], true);
        assert!(!at_launch_with(false));
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        // Window access already allowed.
        let file = crate::settings::scratch("setup-access", "{}");
        assert!(!at_launch_with(true));
        assert_eq!(record()["done"], true);
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn the_record_takes_only_what_setup_writes() {
        assert!(checked(&json!({ "done": true, "later": false, "windows": "skipped" })).is_ok());
        assert!(checked(&json!({ "windows": null })).is_ok());
        assert!(checked(&json!({ "windows": "allowed" })).is_err());
        assert!(checked(&json!({ "done": "yes" })).is_err());
        assert!(checked(&json!({ "dock_saved": {} })).is_err());
        assert!(checked(&json!([1])).is_err());
        let r = merged(&json!({ "windows": "skipped", "later": true }), checked(&json!({ "windows": null, "done": true })).unwrap());
        assert_eq!(r["done"], true);
        assert_eq!(r["later"], true);
        assert!(r.get("windows").is_none());
        assert!(r["at"].is_number());
    }

    #[test]
    fn the_docks_edge_is_the_rails_name_for_it() {
        assert_eq!(edge_of(Some("left\n")), "left");
        assert_eq!(edge_of(Some("right")), "right");
        assert_eq!(edge_of(Some("bottom")), "bottom");
        assert_eq!(edge_of(None), "bottom");
        assert_eq!(edge_of(Some("sideways")), "bottom");
    }
}
