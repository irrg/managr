//! Hiding the Dock while the rail is showing (`hide_dock` in the rail's
//! settings), so the rail can sit where the Dock was. macOS has no switch
//! for it: the Dock auto-hides with a very long delay, so it never comes
//! up (⌥⌘D still shows it). Your own Dock settings are saved first, in
//! state.json, and put back when the rail is switched off, the setting is,
//! or Managr quits from its menu. Killed or crashed, the next launch puts
//! things right. The Dock reads its delay only when it starts, so each
//! change restarts it once (a second's flicker; windows stay put).

use std::process::Command;

use serde_json::{Value, json};

/// How long the pointer must rest at the screen's edge for the Dock: long
/// enough that it never comes.
const NEVER: &str = "1000";
const SAVED: &str = "dock_saved";

static QUITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Managr is quitting: the Dock comes back, and nothing hides it again.
pub fn restore_for_quit() {
    QUITTING.store(true, std::sync::atomic::Ordering::SeqCst);
    apply(false);
}

/// Whether the Dock should be hidden now: the setting's on, and the rail
/// is showing.
pub fn wanted() -> bool {
    let on = |k: &str| crate::settings::get("rail", k).and_then(|v| v.as_bool()).unwrap_or(false);
    on("hide_dock") && !on("hidden")
}

/// Hides or restores the Dock to match `hide`, if it doesn't already. One
/// at a time (they run on threads of their own), and once Managr is
/// quitting, only a restore: a late hide would leave the Dock hidden with
/// nothing saved to bring it back.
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
        // Yours first, as they are (a missing key stays missing).
        crate::state::set(SAVED, json!({ "autohide": read("autohide"), "delay": read("autohide-delay") }));
        write("autohide", Some("true"), "-bool");
        write("autohide-delay", Some(NEVER), "-float");
    } else {
        let saved = crate::state::get(SAVED).unwrap_or(Value::Null);
        for (key, value, kind) in restore_plan(&saved) {
            write(key, value.as_deref(), kind);
        }
        crate::state::set(SAVED, Value::Null);
    }
    restart_dock();
}

/// What putting your Dock settings back writes, from what was saved: (key,
/// value or None to delete it, `defaults` type). A key that was unset is
/// deleted, not written.
fn restore_plan(saved: &Value) -> [(&'static str, Option<String>, &'static str); 2] {
    let text = |k: &str| saved.get(k).and_then(|v| v.as_str()).map(String::from);
    let autohide = text("autohide").map(|v| if v == "1" { "true".to_string() } else { "false".to_string() });
    [("autohide", autohide, "-bool"), ("autohide-delay", text("delay"), "-float")]
}

/// A Dock preference as `defaults` prints it, None when unset.
fn read(key: &str) -> Option<String> {
    let out = Command::new("defaults").args(["read", "com.apple.dock", key]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Sets a Dock preference, or removes it (None: it was unset).
fn write(key: &str, value: Option<&str>, kind: &str) {
    let status = match value {
        Some(v) => Command::new("defaults").args(["write", "com.apple.dock", key, kind, v]).status(),
        None => Command::new("defaults").args(["delete", "com.apple.dock", key]).status(),
    };
    if let Err(e) = status {
        eprintln!("managr: cannot set the Dock's {key}: {e}");
    }
}

fn restart_dock() {
    let _ = Command::new("killall").arg("Dock").status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restoring_writes_what_was_set_and_deletes_what_was_not() {
        let plan = restore_plan(&json!({ "autohide": "1", "delay": "0.5" }));
        assert_eq!(plan, [("autohide", Some("true".into()), "-bool"), ("autohide-delay", Some("0.5".into()), "-float")]);
        let plan = restore_plan(&json!({ "autohide": "0", "delay": null }));
        assert_eq!(plan, [("autohide", Some("false".into()), "-bool"), ("autohide-delay", None, "-float")]);
        // Both missing (saved as null, or not saved at all): both deleted.
        for saved in [json!({ "autohide": null, "delay": null }), json!({}), Value::Null] {
            assert_eq!(restore_plan(&saved), [("autohide", None, "-bool"), ("autohide-delay", None, "-float")]);
        }
    }
}
