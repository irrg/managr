//! What Managr is allowed to do, checked without asking: for the
//! Preferences window's Permissions section. Nothing here shows a prompt.
//! Built-in mods use Managr's permissions; each is listed with the mods
//! that use it (their `capabilities`). Preferences runs as an app of its
//! own, whose permissions aren't Managr's: Managr checks its own and
//! leaves them in a file it reads.

use objc2::msg_send;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Allowed,
    Denied,
    /// macOS hasn't asked yet; it will the first time Managr needs it.
    NotAsked,
    /// Automation: the app isn't running, so macOS can't say.
    Unknown,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Allowed => "Allowed",
            Status::Denied => "Not allowed",
            Status::NotAsked => "Not asked yet",
            Status::Unknown => "Open the app to check",
        }
    }
}

/// One permission: what it's for, its status, and the System Settings page
/// that changes it.
#[derive(Clone, Debug)]
pub struct Permission {
    /// What it's known by: accessibility, screenRecording, calendar,
    /// location, menuBarFile or automation:<bundle id>.
    pub key: String,
    pub title: String,
    pub why: String,
    /// What happens if you say no.
    pub if_not: String,
    pub status: Status,
    pub settings_url: String,
    /// "allow" (Managr's Open panel) or "settings" (System Settings).
    pub action: String,
}

impl Status {
    pub fn key(self) -> &'static str {
        match self {
            Status::Allowed => "allowed",
            Status::Denied => "denied",
            Status::NotAsked => "not_asked",
            Status::Unknown => "unknown",
        }
    }

    fn from_key(k: &str) -> Status {
        match k {
            "allowed" => Status::Allowed,
            "denied" => Status::Denied,
            "not_asked" => Status::NotAsked,
            _ => Status::Unknown,
        }
    }
}

fn file(launch: bool) -> std::path::PathBuf {
    crate::mods::support().join(if launch { "permissions-at-launch.json" } else { "permissions.json" })
}


/// A mod's helper app's permissions (this process's): only what macOS has
/// decided, allowed or not, so a mod lists only what it has asked for.
pub fn decided() -> Vec<serde_json::Value> {
    all()
        .into_iter()
        .filter(|p| p.title != "Accessibility" && matches!(p.status, Status::Allowed | Status::Denied))
        .map(|p| serde_json::json!({ "title": p.title, "why": p.why, "status": p.status.key(), "label": p.status.label(), "settingsUrl": p.settings_url }))
        .collect()
}

/// Managr's permissions, checked now, left for Preferences (`launch`: as
/// they were when Managr started, for "relaunch to apply").
pub fn publish(launch: bool) {
    let list: Vec<serde_json::Value> = all()
        .into_iter()
        .map(|p| serde_json::json!({ "key": p.key, "title": p.title, "why": p.why, "if_not": p.if_not, "status": p.status.key(), "settings_url": p.settings_url, "action": p.action }))
        .collect();
    let _ = std::fs::create_dir_all(crate::mods::support());
    let _ = crate::settings::write_atomic(&file(launch), &serde_json::Value::Array(list).to_string());
}

/// Managr's permissions as it last left them (`launch`: at its start).
pub fn published(launch: bool) -> Vec<Permission> {
    let text = std::fs::read_to_string(file(launch)).unwrap_or_default();
    let list: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap_or_default();
    let s = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    list.iter()
        .map(|v| Permission {
            key: s(v, "key"),
            title: s(v, "title"),
            why: s(v, "why"),
            if_not: s(v, "if_not"),
            status: Status::from_key(&s(v, "status")),
            settings_url: s(v, "settings_url"),
            action: s(v, "action"),
        })
        .collect()
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AEDeterminePermissionToAutomateTarget(target: *const std::ffi::c_void, class: u32, id: u32, ask: bool) -> i32;
    fn AECreateDesc(kind: u32, data: *const std::ffi::c_void, size: isize, out: *mut AEDesc) -> i16;
    fn AEDisposeDesc(desc: *mut AEDesc) -> i16;
}

#[repr(C)]
struct AEDesc {
    kind: u32,
    data: *mut std::ffi::c_void,
}

const TYPE_APPLICATION_BUNDLE_ID: u32 = u32::from_be_bytes(*b"bund");
const TYPE_WILDCARD: u32 = u32::from_be_bytes(*b"****");

/// Whether Managr may control `bundle` with Apple Events, without asking.
fn automation(bundle: &str) -> Status {
    let mut desc = AEDesc { kind: 0, data: std::ptr::null_mut() };
    unsafe {
        if AECreateDesc(TYPE_APPLICATION_BUNDLE_ID, bundle.as_ptr().cast(), bundle.len() as isize, &mut desc) != 0 {
            return Status::Unknown;
        }
        let result = AEDeterminePermissionToAutomateTarget((&desc as *const AEDesc).cast(), TYPE_WILDCARD, TYPE_WILDCARD, false);
        AEDisposeDesc(&mut desc);
        status_of_automation(result)
    }
}

fn status_of_automation(result: i32) -> Status {
    match result {
        0 => Status::Allowed,
        -1743 => Status::Denied,  // errAEEventNotPermitted
        -1744 => Status::NotAsked, // errAEEventWouldRequireUserConsent
        _ => Status::Unknown,      // procNotFound (-600): not running
    }
}

fn calendars() -> Status {
    // EKAuthorizationStatus: 0 not determined, 1 restricted, 2 denied,
    // 3 full access (macOS 14+), 4 write only.
    let status: isize = unsafe { msg_send![objc2::class!(EKEventStore), authorizationStatusForEntityType: 0usize] };
    match status {
        3 => Status::Allowed,
        0 => Status::NotAsked,
        _ => Status::Denied,
    }
}

fn app_name(bundle: &str) -> Option<String> {
    crate::pin::app_path(bundle).and_then(|p| {
        std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned())
    })
}

const PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_";

fn permission(key: &str, title: &str, why: &str, if_not: &str, status: Status, pane: &str) -> Permission {
    let action = if key == MENU_BAR_FILE { "allow" } else { "settings" };
    Permission { key: key.into(), title: title.into(), why: why.into(), if_not: if_not.into(), status, settings_url: format!("{PANE}{pane}"), action: action.into() }
}

/// The menu bar's settings file, chosen in Managr's Open panel.
pub const MENU_BAR_FILE: &str = "menuBarFile";

/// Every permission Managr uses, checked now: its own and its built-in
/// mods'.
pub fn all() -> Vec<Permission> {
    let mut out = vec![
        permission(
            "accessibility",
            "Accessibility",
            "Managr arranges your windows, switches spaces and reads the menu bar.",
            "Without it, spaces and the window engine don't work.",
            if unsafe { AXIsProcessTrusted() } { Status::Allowed } else { Status::Denied }, "Accessibility"),
        permission(
            "screenRecording",
            "Screen Recording",
            "Managr takes small pictures of your windows to show in popovers. Nothing is recorded or saved.",
            "Without it, popovers list windows by name only.",
            if crate::capture::allowed() { Status::Allowed } else { Status::NotAsked }, "ScreenCapture"),
        permission("calendar", "Calendars", "Managr reads your calendar events to show what's next.", "Without it, no events show.", calendars(), "Calendars"),
    ];
    // Location, only once asked: Managr asks the first time a mod wants
    // the Wi-Fi network's name, never ahead.
    let location = crate::wifi::location();
    if shows_location(location) {
        out.push(permission(
            "location",
            "Location",
            "Managr shows your Wi-Fi network's name in the rail. macOS only gives an app the network's name with Location access. Managr doesn't use or store your location.",
            "Without it, the rail shows Connected instead of the network's name.",
            location, "LocationServices"));
    }
    if crate::menubar_items::supported() {
        let status = if crate::menubar_hide::access() { Status::Allowed } else { Status::NotAsked };
        out.push(permission(
            MENU_BAR_FILE,
            "Menu bar items file",
            "Lets Managr hide menu bar icons it already shows in the rail. It only changes the Allow in the Menu Bar switches, and puts them back when you turn this off or quit.",
            "Without it, the icons show in both places.",
            status, "AllFiles"));
    }
    // Automation, for each installed app a built-in mod declares and Managr
    // has asked about.
    let declared: Vec<String> = crate::mods::names().into_iter().filter(|n| crate::mods::is_trusted(n)).flat_map(|n| crate::mods::capabilities(&n)).collect();
    let used = crate::state::get_strings(AUTOMATION_USED);
    for bundle in automation_targets(&declared) {
        let Some(name) = app_name(&bundle) else { continue };
        // Only once asked (allowed or not): an app you never used with
        // Managr has nothing to show, and Managr never asks ahead.
        // Not running reads Unknown: shown only if Managr has scripted it.
        let status = automation(&bundle);
        if !shows_automation(status, used.contains(&bundle)) {
            continue;
        }
        let why = format!("Managr sends {name} commands for the mods below.");
        let if_not = format!("Without it, those mods can't read or control {name}.");
        out.push(permission(&format!("automation:{bundle}"), &format!("Control {name}"), &why, &if_not, status, "Automation"));
    }
    out
}

/// Whether the Location row shows: once macOS has asked.
fn shows_location(status: Status) -> bool {
    matches!(status, Status::Allowed | Status::Denied)
}

/// state.json's list of apps Managr has sent scripts to.
const AUTOMATION_USED: &str = "automation_used";

/// Whether an Automation row shows: decided, or an app Managr has scripted.
fn shows_automation(status: Status, used: bool) -> bool {
    matches!(status, Status::Allowed | Status::Denied) || used
}

/// Records that scripts went to `bundles` (once each).
pub fn note_automation(bundles: &[String]) {
    let mut used = crate::state::get_strings(AUTOMATION_USED);
    let before = used.len();
    for b in bundles {
        if !b.is_empty() && !used.contains(b) {
            used.push(b.clone());
        }
    }
    if used.len() != before
        && let Err(e) = crate::state::try_set(AUTOMATION_USED, serde_json::json!(used))
    {
        eprintln!("managr: can't record scripted apps: {e}");
    }
}

/// The apps named by `automation:<bundle id>` capabilities, once each, in
/// order (`automation:*` names none).
pub fn automation_targets(capabilities: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in capabilities {
        if let Some(b) = c.strip_prefix("automation:")
            && b != "*"
            && !out.iter().any(|o| o == b)
        {
            out.push(b.to_string());
        }
    }
    out
}

/// Whether a capability uses the permission `key`.
pub fn uses(capability: &str, key: &str) -> bool {
    match capability {
        "menuBar" => key == "accessibility",
        "menuBarHiding" => key == MENU_BAR_FILE,
        "automation:*" => key.starts_with("automation:"),
        c => c == key,
    }
}

/// Opens a System Settings page.
pub fn open_settings(url: &str) {
    let _ = std::process::Command::new("open").arg(url).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automation_results_read_as_statuses() {
        assert_eq!(status_of_automation(0), Status::Allowed);
        assert_eq!(status_of_automation(-1743), Status::Denied);
        assert_eq!(status_of_automation(-1744), Status::NotAsked);
        assert_eq!(status_of_automation(-600), Status::Unknown);
    }

    #[test]
    fn automation_rows_show_once_decided_or_used() {
        assert!(shows_automation(Status::Allowed, false));
        assert!(shows_automation(Status::Denied, false));
        assert!(!shows_automation(Status::Unknown, false));
        assert!(!shows_automation(Status::NotAsked, false));
        assert!(shows_automation(Status::Unknown, true));
    }

    #[test]
    fn the_location_row_shows_once_asked() {
        assert!(shows_location(Status::Allowed));
        assert!(shows_location(Status::Denied));
        assert!(!shows_location(Status::NotAsked));
        assert!(!shows_location(Status::Unknown));
    }

    #[test]
    fn capabilities_map_to_permissions() {
        assert!(uses("location", "location"));
        assert!(uses("menuBar", "accessibility"));
        assert!(uses("menuBarHiding", MENU_BAR_FILE));
        assert!(uses("calendar", "calendar"));
        assert!(uses("automation:*", "automation:com.apple.Music"));
        assert!(uses("automation:com.apple.Music", "automation:com.apple.Music"));
        assert!(!uses("automation:com.apple.finder", "automation:com.apple.Music"));
        assert!(!uses("screenRecording", "calendar"));
        let caps: Vec<String> = ["automation:a", "calendar", "automation:*", "automation:b", "automation:a"].map(String::from).to_vec();
        assert_eq!(automation_targets(&caps), vec!["a", "b"]);
    }
}
