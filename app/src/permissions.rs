//! What Managr is allowed to do, checked without asking: for the
//! Preferences window's Permissions section. Nothing here shows a prompt.
//! Preferences runs as an app of its own, whose permissions aren't
//! Managr's: Managr checks its own and leaves them in a file it reads.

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
    pub title: String,
    pub why: String,
    pub status: Status,
    pub settings_url: String,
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

/// What Managr itself still needs: Accessibility (the window engine).
/// What mods do that macOS asks about runs in their own helper apps.
pub fn managr_own() -> Vec<Permission> {
    all().into_iter().filter(|p| p.title == "Accessibility").collect()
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
    let list: Vec<serde_json::Value> = managr_own()
        .into_iter()
        .map(|p| serde_json::json!({ "title": p.title, "why": p.why, "status": p.status.key(), "settings_url": p.settings_url }))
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
        .map(|v| Permission { title: s(v, "title"), why: s(v, "why"), status: Status::from_key(&s(v, "status")), settings_url: s(v, "settings_url") })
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

/// The apps Managr scripts, and why: browsers it reads tabs from, Music,
/// and Finder (for Trash).
const SCRIPTED: &[(&str, &str)] = &[
    ("com.apple.Safari", "Read and switch tabs"),
    ("company.thebrowser.dia", "Read and switch tabs"),
    ("com.google.Chrome", "Read and switch tabs"),
    ("com.apple.Music", "Lets mods play, pause and skip"),
    ("com.apple.finder", "Lets Trash count and empty what's in it"),
];

/// Every permission, checked now.
pub fn all() -> Vec<Permission> {
    let mut out = vec![
        Permission {
            title: "Accessibility".into(),
            why: "Arrange windows and switch spaces".into(),
            status: if unsafe { AXIsProcessTrusted() } { Status::Allowed } else { Status::Denied },
            settings_url: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility".into(),
        },
        Permission {
            title: "Screen Recording".into(),
            why: "Window pictures in popovers".into(),
            status: if crate::capture::allowed() { Status::Allowed } else { Status::NotAsked },
            settings_url: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture".into(),
        },
        Permission {
            title: "Calendars".into(),
            why: "Today's events".into(),
            status: calendars(),
            settings_url: "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars".into(),
        },
    ];
    // Automation, for each scripted app that's installed.
    for (bundle, why) in SCRIPTED {
        let Some(name) = app_name(bundle) else { continue };
        out.push(Permission {
            title: format!("Control {name}"),
            why: why.to_string(),
            status: automation(bundle),
            settings_url: "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation".into(),
        });
    }
    out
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
}
