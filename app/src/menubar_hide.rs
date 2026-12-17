//! Hiding macOS's menu bar while the menu bar band is in the rail
//! (`hide_menu_bar` in the menubar mod's settings). It's System Settings'
//! "Automatically hide and show the menu bar: Always", the global
//! `_HIHideMenuBar`; app menus still come down when the pointer reaches
//! the top. Your own value is saved first, in state.json, and put back
//! when the band leaves the rail, the rail or the setting is off, or
//! Managr quits from its menu. Killed or crashed, the next launch puts it
//! right. Apps pick the change up from a distributed notification.

use std::process::Command;

use serde_json::{Value, json};

const KEY: &str = "_HIHideMenuBar";
const SAVED: &str = "menu_bar_saved";
const CHANGED: &str = "AppleInterfaceMenuBarHidingChangedNotification";

static QUITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Managr is quitting: the menu bar comes back, and nothing hides it again.
pub fn restore_for_quit() {
    QUITTING.store(true, std::sync::atomic::Ordering::SeqCst);
    apply(false);
}

/// Whether the menu bar should be hidden now: the setting's on, the rail
/// is showing, and the band is in it.
pub fn wanted() -> bool {
    let on = crate::settings::get("menubar", "hide_menu_bar").and_then(|v| v.as_bool()).unwrap_or(false);
    let hidden = crate::settings::get("rail", "hidden").and_then(|v| v.as_bool()).unwrap_or(false);
    let items = crate::settings::get("rail", "items");
    on && !hidden && band_in(items.as_ref())
}

/// Whether the rail's `items` hold the menu bar band.
fn band_in(items: Option<&Value>) -> bool {
    items.and_then(|v| v.as_array()).is_some_and(|a| a.iter().any(|i| i.as_str() == Some("menubar")))
}

/// Hides or restores the menu bar to match `hide`, if it doesn't already.
/// One at a time, and once Managr is quitting, only a restore.
pub fn apply(hide: bool) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if hide && QUITTING.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let hidden = crate::state::get(SAVED).is_some_and(|v| !v.is_null());
    if hide == hidden {
        return;
    }
    if hide {
        // Yours first, as it is (a missing key stays missing).
        crate::state::set(SAVED, json!({ "hide": read() }));
        write(Some("true"));
    } else {
        let saved = crate::state::get(SAVED).unwrap_or(Value::Null);
        write(restore_plan(&saved).as_deref());
        crate::state::set(SAVED, Value::Null);
    }
    announce();
}

/// What putting your value back writes: "true"/"false", or None to delete
/// the key (it was unset, or nothing was saved).
fn restore_plan(saved: &Value) -> Option<String> {
    let v = saved.get("hide")?.as_str()?;
    Some(if v == "1" { "true" } else { "false" }.to_string())
}

/// The global value as `defaults` prints it ("1"/"0"), None when unset.
fn read() -> Option<String> {
    let out = Command::new("defaults").args(["read", "-g", KEY]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Sets the global value, or removes it (None: it was unset).
fn write(value: Option<&str>) {
    let status = match value {
        Some(v) => Command::new("defaults").args(["write", "-g", KEY, "-bool", v]).status(),
        None => Command::new("defaults").args(["delete", "-g", KEY]).status(),
    };
    if let Err(e) = status {
        eprintln!("managr: cannot set {KEY}: {e}");
    }
}

/// Tells running apps (and the menu bar) the setting changed.
fn announce() {
    let script = format!(
        "ObjC.import('Foundation'); $.NSDistributedNotificationCenter.defaultCenter\
         .postNotificationNameObjectUserInfoDeliverImmediately('{CHANGED}', $(), $(), true)"
    );
    if let Err(e) = Command::new("osascript").args(["-l", "JavaScript", "-e", &script]).status() {
        eprintln!("managr: cannot announce the menu bar change: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restoring_writes_what_was_set_and_deletes_what_was_not() {
        assert_eq!(restore_plan(&json!({ "hide": "1" })), Some("true".into()));
        assert_eq!(restore_plan(&json!({ "hide": "0" })), Some("false".into()));
        for saved in [json!({ "hide": null }), json!({}), Value::Null] {
            assert_eq!(restore_plan(&saved), None);
        }
    }

    #[test]
    fn only_with_the_band_in_the_rail() {
        assert!(band_in(Some(&json!(["trash", "menubar"]))));
        assert!(!band_in(Some(&json!(["trash", "preferences"]))));
        assert!(!band_in(None));
    }
}
